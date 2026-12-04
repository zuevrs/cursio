//! The field of a new omp Thread stands where it first stood (`fix40_omp_field_drops`). The owner, 2026-10-23: when a chat with omp is
//! opened the field is in the middle for a second and then goes down to the foot by itself. A Thread in which the person has said nothing
//! does not move its field; a Thread that is not new (a session was asked for, or the pane began anew for want of one) has it at the
//! foot from its first frame; and what really goes wrong in the room, or is said in it, brings it down, gliding.
//!
//! Each test is one way in which the start of an omp Thread could end the empty room, told to the window as the program of the pane tells
//! it (`chat::Event`s by hand: no agent runs), and every frame of it is written down: the log (its items, `ready`, the state), what the room
//! wanted and where the field was drawn, so that a failure says what ended the room and when.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::widgets;
use std::time::Duration;

/// The window the Thread is drawn in.
const WIDTH: f32 = 900.0;
const HEIGHT: f32 = 600.0;

/// How near is the same place: the middle has a point of its own at times (`newroom::pad_for`), and a move is tens of points.
const SAME: f32 = 1.0;

/// How far over the pane's foot the bottom of a field that stands at the foot is: the 40 points that it was, and the foot row of 32 that stands under the card in every Thread (the
/// model, the access and the ring are under the field now, the owner's A868 to A874), so a field at the foot ends 72 points over it and a field in the middle hundreds.
pub(super) const AT_THE_FOOT: f32 = 40.0 + field::FOOT_ROW;

/// How the pane of a Thread that has just begun came to be, as the window that made it knows before the program says a word.
#[derive(Clone, Copy)]
pub(super) enum Begins {
    /// A new Thread: nothing asked it to go back to anything.
    New,
    /// A Terminal that was switched to a Thread and found no session to go back to (`Terminal::begins_anew`).
    Anew,
    /// A Thread that was started to go back to this session (`Terminal::resumes`, the `resume` of a card).
    Asked(&'static str),
    /// A Thread that was started with a line that says `--resume` this session, and that nothing told that it resumes it: what a tab that a window
    /// restored without its saved session, or a line that a person typed, is (`Terminal::thread_goes_back_to`, build225 item 5).
    Line(&'static str),
}

pub(super) fn hello(ready: bool, session: Option<&str>) -> Event {
    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready, session: session.map(str::to_string) }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn note(text: &str, bad: bool) -> Event {
    Event::Note { text: text.into(), bad }
}

fn thought(text: &str) -> Event {
    Event::Thought { text: text.into() }
}

/// What omp's start tells once it has answered `initialize`: about the agent, and no part of the conversation.
fn answers() -> Vec<Event> {
    vec![Event::Forkable { can: true }, Event::Takes { image: true }, Event::Rewindable { can: true }, Event::Steerable { can: true }]
}

/// The commands that omp says it has: the longest list of any agent, which is what a `/` lists.
fn commands(count: usize) -> Event {
    Event::Commands { items: (1..=count).map(|n| chat::Command { name: format!("omp{n}"), about: "does a thing".into(), hint: None }).collect() }
}

/// A window over the pane of an omp Thread that has just begun: the pane knows how it begins (`begins`) and the log has what the program
/// said first (`first`), both before the first frame, as in the window that makes the pane and the view of its Thread.
pub(super) fn omp_window(cx: &mut TestAppContext, begins: Begins, first: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let guard = lock_window();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ctx_dir = crate::chat::context_dir();
        let _ = std::fs::create_dir_all(&ctx_dir);
        let _ = std::fs::set_permissions(&ctx_dir, std::fs::Permissions::from_mode(0o700));
    }
    let server = Session::connect(false).expect("a server inside the test");
    let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(3) };
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminal = cx.new(|cx| Terminal::attach(&server, &info, theme.term, cx));
        // The stand-in server has no pane 3 (see `chat_window`).
        server.unregister(info.id);
        terminal.update(cx, |terminal, cx| match begins {
            Begins::New => {}
            Begins::Anew => terminal.begins_anew(),
            Begins::Asked(session) => terminal.resumes(session.to_string()),
            Begins::Line(session) => {
                // The line is the pane's own and the pane is attached to nothing, so the hold and its release only set it: nothing starts.
                terminal.hold_for_switch_lookup();
                terminal.finish_switch_lookup(Some(format!("\"$CURSIO_BIN\" acp --name omp --resume {session} -- omp acp\r")), None, cx);
            }
        });
        terminal.update(cx, |terminal, cx| terminal.hears(&first, cx));
        let (handle, view) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                if !view.draft(cx).is_empty() {
                    view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                }
                view.mentions = Default::default();
                view.mentions.skilling = false;
                view.mentions.skills = Some(Arc::new(Vec::new()));
                view
            })
        })
        .expect("a window");
        (guard, handle, terminal, view)
    })
}

/// What a frame drew of the field, and what the room knew in it.
#[derive(Clone, Debug)]
pub(super) struct Frame {
    /// How long after the first frame, on the clock of the motion.
    pub(super) at: u64,
    /// The top and the bottom of the card of the field; none where a band stands in its place (a Thread whose program ended).
    field: Option<(f32, f32)>,
    /// Whether the row over the field is drawn, which it is only where the field stands in the middle.
    middle: bool,
    /// Whether the field is on a move between its two stands.
    moving: bool,
    /// The line of the log, the state, what the room wanted and what stood in it, for a failure to say.
    pub(super) line: String,
}

/// One word for an item of the log.
fn tag(item: &Item) -> String {
    let short = |text: &str| text.trim().chars().take(24).collect::<String>();
    match item {
        Item::Note { text, bad } => format!("Note{}({})", if *bad { "!" } else { "" }, short(text)),
        Item::User { text, .. } => format!("User({})", short(text)),
        Item::Said(text) => format!("Said({})", short(text)),
        Item::Thought(text) => format!("Thought({})", short(text)),
        Item::Tool(_) => "Tool".to_string(),
        Item::Plan(_) => "Plan".to_string(),
        Item::Ask(_) => "Ask".to_string(),
        Item::Footer { .. } => "Footer".to_string(),
        Item::Report { name, .. } => format!("Report({})", short(name)),
        Item::Checkpoint { .. } | Item::Undone { .. } => "Checkpoint".to_string(),
        Item::Failure(failure) => format!("Failure({})", short(&failure.title)),
        Item::Git(_) => "Git".to_string(),
        Item::Help(_) => "Help".to_string(),
    }
}

/// The names of what stood in the room in the frame that was drawn: the states and the lines of the start.
fn room_names() -> String {
    let all = crate::probe::all();
    let mut names: Vec<&str> = all
        .lines()
        .filter_map(|line| line.split(':').next())
        .filter(|name| matches!(*name, "chat-state-loading" | "chat-state-anew" | "chat-state-skeleton" | "chat-state-silent" | "chat-state-failed" | "chat-starting" | "chat-edge"))
        .collect();
    names.sort_unstable();
    names.join(" ")
}

/// What the log says, the state it is in and what the room wants, in a line.
fn log_line(view: &ChatView, cx: &App) -> String {
    let terminal = view.terminal.read(cx);
    let Some(log) = terminal.chat() else { return "no log yet".to_string() };
    let items: Vec<String> = log.items.iter().map(tag).collect();
    format!(
        "items {items:?} ready {} over {} session {:?} anew {} state \"{}\" wants_middle {} drawn [{}]",
        log.ready,
        log.over,
        log.session,
        terminal.began_anew(),
        view.states.read(cx).line(cx),
        view.wants_middle(cx),
        room_names(),
    )
}

/// The window drawn once, `ms` of the clock after the last frame, and what it drew.
fn draw(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, at: u64, ms: u64) -> Frame {
    widgets::advance_clock(Duration::from_millis(ms));
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    let field = crate::probe::drawn_of("chat-field").map(|(_, top, _, height, ..)| (top, top + height));
    let middle = crate::probe::drawn_of("chat-new-folder").is_some();
    let moving = view.read(cx).placing.slide.borrow().moving();
    let card = field.map_or("none (a band stands there)".to_string(), |(top, bottom)| format!("{top:>5.1}..{bottom:>5.1}"));
    let line = format!("{at:>5} ms | field {card} | {} moving {moving:<5} | {}", if middle { "MIDDLE" } else { "foot  " }, log_line(view.read(cx), cx));
    Frame { at, field, middle, moving, line }
}

impl Frame {
    /// The top of the card of the field, and not a number where there is no card.
    fn top(&self) -> f32 {
        self.field.map_or(f32::NAN, |card| card.0)
    }

    /// The bottom of the card of the field.
    fn bottom(&self) -> f32 {
        self.field.map_or(f32::NAN, |card| card.1)
    }
}

/// What the window hears at one moment of a script (milliseconds after the first frame). An empty list is a frame and nothing else.
type Moment = (u64, Vec<Event>);

/// The frames of a script: the window at its size, then for each moment what is heard at it and a frame.
pub(super) fn play(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, script: Vec<Moment>) -> Vec<Frame> {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(WIDTH), px(HEIGHT)));
        window.bounds_changed(cx);
        let mut at = 0;
        let mut frames = Vec::new();
        for (when, events) in script {
            if !events.is_empty() {
                terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
                view.update(cx, |view, cx| view.sync(cx));
            }
            frames.push(draw(view, window, cx, when, when - at));
            at = when;
        }
        frames
    })
    .unwrap()
}

/// The moments of the start of a new omp Thread: the first frame, omp's first answers a third of a second in, the agent up at a second
/// (its hello, and the commands that it tells then), and frames of all of it: while a glide of 200 ms would be on its way, after it, and
/// at the 2.6 and the 5 seconds that follow. At 2 seconds nothing is told, and `at` says what else is.
fn start(session: Option<&str>) -> Vec<Moment> {
    let mut script: Vec<Moment> = [0, 300, 600, 1000, 1030, 1100, 1300, 2000, 2030, 2100, 2300, 2600, 5000].into_iter().map(|at| (at, Vec::new())).collect();
    also(&mut script, 300, answers());
    also(&mut script, 1000, vec![hello(true, session), commands(48)]);
    script
}

/// What else is heard at the moment `at` of a script, after what is there.
fn also(script: &mut [Moment], at: u64, events: Vec<Event>) {
    script.iter_mut().find(|(when, _)| *when == at).unwrap_or_else(|| panic!("no moment at {at} ms")).1.extend(events);
}

/// Every frame, one to a line, for a failure to say.
pub(super) fn timeline(frames: &[Frame]) -> String {
    frames.iter().map(|frame| frame.line.as_str()).collect::<Vec<_>>().join("\n")
}

/// The field is where it first stood in every frame, and is on no move.
fn stays(frames: &[Frame], what: &str) {
    let first = &frames[0];
    for frame in frames {
        assert!(
            (frame.top() - first.top()).abs() <= SAME && frame.middle == first.middle && !frame.moving,
            "{what}: the field moved by itself, at {} ms (it stood at {} in the first frame):\n{}",
            frame.at,
            first.top(),
            timeline(frames)
        );
    }
}

/// The field first stands in the middle, goes down to the foot on a move and stays there.
fn comes_down_gliding(frames: &[Frame], what: &str) {
    let (first, last) = (&frames[0], frames.last().unwrap());
    assert!(first.middle && first.top() > HEIGHT / 3.0 && first.bottom() < HEIGHT * 2.0 / 3.0, "{what}: it first stands in the middle:\n{}", timeline(frames));
    assert!(!last.middle && HEIGHT - last.bottom() < AT_THE_FOOT, "{what}: it ends at the foot:\n{}", timeline(frames));
    assert!(frames.iter().any(|frame| frame.moving), "{what}: it glides, and does not jump:\n{}", timeline(frames));
    let tops: Vec<f32> = frames.iter().map(Frame::top).collect();
    assert!(tops.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "{what}: it only goes down: {tops:?}\n{}", timeline(frames));
    assert!(
        frames.iter().any(|frame| frame.top() > first.top() + 20.0 && frame.top() < last.top() - 5.0),
        "{what}: a frame of it is on the way:\n{}",
        timeline(frames)
    );
}

/// The field stands in the middle in every frame, the first to the last.
fn in_the_middle(frames: &[Frame], what: &str) {
    stays(frames, what);
    let first = &frames[0];
    assert!(first.middle && first.top() > HEIGHT / 3.0 && first.bottom() < HEIGHT * 2.0 / 3.0, "{what}: it stands in the middle:\n{}", timeline(frames));
}

/// The field stands at the foot in every frame, the first to the last.
pub(super) fn at_the_foot(frames: &[Frame], what: &str) {
    stays(frames, what);
    let first = &frames[0];
    assert!(!first.middle && HEIGHT - first.bottom() < AT_THE_FOOT, "{what}: it stands at the foot:\n{}", timeline(frames));
}

/// The frames from the moment `at` on, with the last one before it first: where a move that something told then begins from.
fn from(frames: &[Frame], at: u64) -> Vec<Frame> {
    let ix = frames.iter().position(|frame| frame.at >= at).expect("a frame at that time");
    frames[ix.saturating_sub(1)..].to_vec()
}

/// The frames before the moment `at`.
fn before(frames: &[Frame], at: u64) -> Vec<Frame> {
    frames.iter().filter(|frame| frame.at < at).cloned().collect()
}

// ---- 1. the pane began anew ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_thread_that_began_anew_keeps_its_field_at_the_foot_from_its_first_frame(cx: &mut TestAppContext) {
    // The pane was a Terminal with omp and was switched to a Thread that found no session to go back to. While the agent starts the room
    // stands in the middle (`starting`), and once the agent is up the Thread is `State::Anew`, which has the room it always had with the
    // field at the foot: two rules that disagreed, and the field went down by itself. The pane knows that it begins anew before the first
    // frame, so the field is where that room has it from the first frame.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Anew, vec![Event::Reset, hello(false, None)]);
    let frames = play(cx, handle, &terminal, &view, start(Some("omp-1")));
    at_the_foot(&frames, "a Thread that began anew");
    let last = frames.last().unwrap();
    assert!(last.line.contains("state \"new:") && last.line.contains("chat-state-anew"), "and it says why it is new once it is up:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn a_thread_that_began_anew_and_has_a_quiet_note_from_its_start_keeps_its_field_at_the_foot(cx: &mut TestAppContext) {
    // What a plain start says of itself once the agent is up (an omp that fell back from its RPC to ACP) does not turn the room of a Thread
    // that began anew into a plain one: it keeps its line, and its field.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Anew, vec![Event::Reset, hello(false, None)]);
    let mut script = start(Some("omp-1"));
    also(&mut script, 1000, vec![note("omp ended before it answered. This Thread starts it again with omp acp.", false)]);
    let frames = play(cx, handle, &terminal, &view, script);
    at_the_foot(&frames, "a Thread that began anew, with a quiet note of its start");
}

// ---- 2. a start that is not quiet ----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_new_thread_of_omp_that_starts_plainly_keeps_its_field_in_the_middle_from_its_first_frame_to_the_end_of_its_start(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let frames = play(cx, handle, &terminal, &view, start(Some("omp-1")));
    in_the_middle(&frames, "a plain start of omp");
    assert!(frames.iter().all(|frame| frame.line.contains("state \"plain\"")), "it is the plain room all the way:\n{}", timeline(&frames));
    // Mended by build81 b3 and again by build240 (his A709): the line of the start comes `START_AFTER` after the start began (two seconds, and six since fix478; the
    // owner's A471: the field is ready at once and one quiet line says that the agent starts), so a start that is over in a second (the agent says it is up
    // at 1000 ms in `start`) never shows it, and the field is where it was all the while. The next test is a start that takes longer.
    assert!(frames.iter().all(|frame| !frame.line.contains("chat-starting")), "a start of one second says nothing:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn a_start_of_omp_that_takes_four_and_a_half_seconds_shows_no_line_at_all_and_the_field_stays(cx: &mut TestAppContext) {
    // fix478 (his A998d): the starts of his own window take 3.6 to 4.7 s and the quiet of a start is six seconds, so nothing says that omp is on its way, before the
    // agent is up or after, and the field stands in the middle in every frame.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script: Vec<Moment> = [0, 300, 1000, 1999, 2000, 2030, 2300, 4000, 4030, 4500, 4530, 4800, 8000].into_iter().map(|at| (at, Vec::new())).collect();
    also(&mut script, 300, answers());
    also(&mut script, 4500, vec![hello(true, Some("omp-1")), commands(48)]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&frames, "a start of omp that takes four and a half seconds");
    assert!(frames.iter().all(|frame| !frame.line.contains("chat-starting")), "no line in a start that is over in four and a half seconds:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn a_start_of_omp_that_takes_more_than_six_seconds_has_its_quiet_line_from_six_seconds_on_until_the_agent_is_up_and_the_field_stays(cx: &mut TestAppContext) {
    // build240 (his A709): nothing for two seconds, then `Starting omp...` until the agent is up, and the field in the middle in every frame. Mended by fix478 (his
    // A998d): six seconds, and the agent up at eight.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script: Vec<Moment> = [0, 300, 1000, 3000, 5999, 6000, 6030, 6300, 8000, 8030, 8300, 10000].into_iter().map(|at| (at, Vec::new())).collect();
    also(&mut script, 300, answers());
    also(&mut script, 8000, vec![hello(true, Some("omp-1")), commands(48)]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&frames, "a start of omp that takes eight seconds");
    assert!(frames.iter().filter(|frame| frame.at < 6000).all(|frame| !frame.line.contains("chat-starting")), "nothing in the first six seconds:\n{}", timeline(&frames));
    assert!(frames.iter().filter(|frame| frame.at >= 6000 && frame.at < 8000).all(|frame| frame.line.contains("chat-starting")), "the line from the sixth second on:\n{}", timeline(&frames));
    assert!(frames.iter().filter(|frame| frame.at >= 8000).all(|frame| !frame.line.contains("chat-starting")), "and it is gone when the agent is up:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn the_quiet_notes_that_a_start_of_omp_puts_there_by_itself_do_not_move_the_field(cx: &mut TestAppContext) {
    // A plain start says by itself how it went: an omp that fell back from its RPC to ACP (r67), an MCP server that was left out. Told after
    // the hello, as the engine tells them (before it they are dropped once the agent is up).
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script = start(Some("omp-1"));
    also(&mut script, 1000, vec![note("omp ended before it answered. This Thread starts it again with omp acp.", false), note("MCP server cursio could not start and was left out.", false)]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&frames, "a start of omp with the notes of its start");
    // fix125: the omp note is in plain words now, so the log's line of it begins `omp ended` (it began `omp --mode rpc ended`).
    assert!(frames.last().unwrap().line.contains("Note(omp ended before it answ"), "the notes are in the log, told and not hidden:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn a_notice_of_an_extension_of_omp_that_comes_when_the_agent_is_up_does_not_move_the_field(cx: &mut TestAppContext) {
    // An extension of omp that notifies, sets a status or sets a widget sends `extension_ui_request` (`notify`, `setStatus`, `setWidget`). The
    // bridge words each as a thought in brackets (`translate_event_to_acp`: `\n[words]\n`, pinned by `acp::tests::omp_retry_line`) and the
    // engine tells it as `Event::Thought` outside a turn as well: a row that is no word of the person and no word of the agent, but not a
    // note either, so it ended the empty room a moment after the agent was up.
    let _clock = widgets::step_clock_in_test();
    for (what, chunk) in [("a status", "\n[hindsight: memory ready]\n"), ("a widget", "\n[plan: step 1 / step 2]\n"), ("a notification", "\n[Loaded 3 extensions]\n")] {
        let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
        let mut script = start(Some("omp-1"));
        also(&mut script, 1000, vec![thought(chunk)]);
        let frames = play(cx, handle, &terminal, &view, script);
        in_the_middle(&frames, &format!("{what} of an extension, told with the hello"));
        assert!(frames.last().unwrap().line.contains("Thought("), "{what}: the notice is in the log, told and not hidden:\n{}", timeline(&frames));
    }
}

#[gpui_kit::test]
fn a_notice_of_an_extension_of_omp_that_comes_a_second_after_the_start_does_not_move_the_field(cx: &mut TestAppContext) {
    // The same, told on its own when the Thread has stood in the middle for two seconds, and two of them in a row (the log joins them).
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script = start(Some("omp-1"));
    also(&mut script, 2000, vec![thought("\n[hindsight: memory ready]\n"), thought("\n[Loaded 3 extensions]\n")]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&frames, "two notices of extensions, told after the start");
}

#[gpui_kit::test]
fn a_notice_of_an_extension_of_omp_that_comes_before_the_agent_is_up_does_not_move_the_field(cx: &mut TestAppContext) {
    // An extension that notifies as it loads speaks before the agent has answered `session/new`: the log has a row while `ready` is false.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script = start(Some("omp-1"));
    also(&mut script, 300, vec![thought("\n[hindsight: loading]\n")]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&frames, "a notice of an extension, told while the agent starts");
}

#[gpui_kit::test]
fn what_omp_says_or_does_by_itself_and_a_failure_in_its_start_bring_the_field_down_gliding(cx: &mut TestAppContext) {
    // Something said, something done, a plan, a note of a failure and a thought that is not a notice are not the empty room any more: the
    // field is under the conversation, as in every Thread, and gets there on a move, at the moment the room ended and not before.
    let _clock = widgets::step_clock_in_test();
    let said = vec![Event::Said { text: "Hello. I am omp.".into(), fresh: true }];
    let tool = vec![Event::ToolBegan { id: "t1".into(), title: "read file".into(), kind: "read".into(), parent: None, agent: None, args: None }];
    let plan = vec![Event::Plan { steps: vec![crate::acp::Step { what: "look".into(), status: crate::acp::StepStatus::Doing }] }];
    let failed = vec![note("Refused host tool call: pane_list", true)];
    let thinks = vec![thought("Let me look at the folder first.")];
    for (what, events) in [("something said", said), ("something done", tool), ("a plan", plan), ("a note of a failure", failed), ("a thought of the agent", thinks)] {
        let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
        let mut script = start(Some("omp-1"));
        also(&mut script, 2000, events);
        let frames = play(cx, handle, &terminal, &view, script);
        in_the_middle(&before(&frames, 2000), &format!("{what}, before it is told"));
        comes_down_gliding(&from(&frames, 2000), what);
    }
}

// ---- 3. a session that was asked for ---------------------------------------------------------------------------------------------

/// What omp tells of a session that it goes back to: that it loads, the rows of its history, and once it is up that it told two things.
fn history(script: &mut [Moment]) {
    also(script, 300, vec![Event::Loading { total: 2 }]);
    also(script, 600, vec![user("an earlier message"), Event::Said { text: "An earlier answer.".into(), fresh: true }]);
    also(script, 1000, vec![Event::Resumed { loaded: true, told: 2 }]);
}

#[gpui_kit::test]
fn a_thread_that_was_asked_to_go_back_to_a_session_has_its_field_at_the_foot_from_its_first_frame_with_the_loading_state_in_the_room(cx: &mut TestAppContext) {
    // The pane knows that it asked for a session (`Terminal::resumes`, the `resume` of a card), and so does the first thing the program says:
    // the Thread is `Loading`, which is not the empty room, so the field is at the foot from the first frame, with the wait over it; and it is
    // there when the history comes, and when it is shown.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("omp-old"), vec![Event::Reset, hello(false, Some("omp-old"))]);
    let mut script = start(Some("omp-old"));
    history(&mut script);
    let frames = play(cx, handle, &terminal, &view, script);
    at_the_foot(&frames, "a Thread that was asked to go back to a session");
    assert!(frames[0].line.contains("chat-state-loading"), "the first frame has the wait for the session in the room:\n{}", timeline(&frames));
    assert!(frames.iter().take_while(|frame| frame.at < 1000).all(|frame| frame.line.contains("chat-state-loading")), "and so has every frame until it is up:\n{}", timeline(&frames));
    cx.update_window(handle, |_, _, cx| assert!(view.read(cx).rows.len() >= 2, "the history is in the list")).unwrap();
}

#[gpui_kit::test]
fn a_thread_that_was_asked_to_go_back_to_a_session_has_its_field_at_the_foot_before_the_program_has_said_which(cx: &mut TestAppContext) {
    // The pane knows that it asked, and the log does not yet: the program has said that it begins and nothing more, so the log has no
    // session. The room is the wait for the session all the same, and the field is not in the middle for the moments before the hello.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("omp-old"), vec![Event::Reset]);
    let mut script = start(Some("omp-old"));
    history(&mut script);
    // The hello with the session comes first of what is told at 300 ms, before the answers of the agent and the loading.
    script[1].1.insert(0, hello(false, Some("omp-old")));
    let frames = play(cx, handle, &terminal, &view, script);
    at_the_foot(&frames, "a Thread that was asked to go back to a session, before its program has said which");
    assert!(frames[0].line.contains("chat-state-loading"), "the first frame has the wait for the session in the room:\n{}", timeline(&frames));
}

// ---- 3b. a session that was asked for and has no rows to show --------------------------------------------------------------------

/// What omp tells of a session that it goes back to and tells no rows of: nothing after its first hello, and once it is up that it went back
/// and told none. `loaded` is whether the agent tells what was said in a session at all, which is how an agent says that it does not.
fn told_none(script: &mut [Moment], loaded: bool) {
    also(script, 1000, vec![Event::Resumed { loaded, told: 0 }]);
}

#[gpui_kit::test]
fn a_session_that_the_agent_only_goes_on_from_has_its_field_at_the_foot_from_the_first_frame_to_the_last_with_its_line_in_the_room(cx: &mut TestAppContext) {
    // An agent that does not tell what was said in a session (`loaded` false) leaves a room that says so (`State::Silent`): it is no empty room,
    // which a new Thread has, so the field stays where the wait for the session had it and nothing moves when the agent is up.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("omp-old"), vec![Event::Reset, hello(false, Some("omp-old"))]);
    let mut script = start(Some("omp-old"));
    told_none(&mut script, false);
    let frames = play(cx, handle, &terminal, &view, script);
    at_the_foot(&frames, "a Thread that was asked to go back to a session that its agent only goes on from");
    assert!(frames.iter().filter(|frame| frame.at < 1000).all(|frame| frame.line.contains("chat-state-loading")), "the wait is in the room until the agent is up:\n{}", timeline(&frames));
    assert!(frames.iter().filter(|frame| frame.at >= 1000).all(|frame| frame.line.contains("chat-state-silent")), "and then the line of what the agent does not show:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn a_session_that_was_asked_for_and_loads_with_nothing_in_it_keeps_its_field_at_the_foot_from_the_first_frame_to_the_last(cx: &mut TestAppContext) {
    // b51, TURNED (his answer of 2026-11-02 14:33, taken as the recommended one: the field is held at the foot until the Thread has rows). A session that
    // the agent told and that had nothing in it is an empty conversation (`chat_states::state_of`, pinned there) with the plain room, and the plain room of
    // a NEW Thread has its field in the middle (`plain_fresh`). This Thread was asked to go back to a session, though (`Terminal::resumes`): while it
    // loaded the field stood at the foot under the wait, and it went up to the middle once, when the agent said that it was up, which a person who had
    // asked for a session that is there saw as the field jumping for nothing. It stays where the wait had it (`field_wants_middle`, `went_back`); the
    // room has no row over the field and no starters under it, as a room whose field is at the foot never has, and the first message comes in over the
    // field where it stands, so nothing glides at any time (`at_the_foot` reads that every frame is on no move).
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("omp-old"), vec![Event::Reset, hello(false, Some("omp-old"))]);
    let mut script = start(Some("omp-old"));
    told_none(&mut script, true);
    also(&mut script, 2000, vec![user("Begin with the tests."), Event::Started, Event::Working { doing: None, secs: 0 }]);
    let frames = play(cx, handle, &terminal, &view, script);
    let (empty, said): (Vec<Frame>, Vec<Frame>) = frames.iter().cloned().partition(|frame| frame.at < 2000);
    at_the_foot(&empty, "a session that was asked for and loaded with nothing in it");
    let loading = before(&frames, 1000);
    assert!(loading.iter().all(|frame| frame.line.contains("chat-state-loading")), "the wait is in the room until the agent is up:\n{}", timeline(&frames));
    assert!(
        empty.iter().filter(|frame| frame.at >= 1000).all(|frame| frame.line.contains("state \"plain\"") && frame.line.contains("wants_middle false")),
        "once it is up the room is the plain one, and it asks for no middle:\n{}",
        timeline(&frames)
    );
    // The first message comes in over the field where it stands: the field is at the foot in every frame of it, and on no move.
    assert!(!said.is_empty(), "frames after the message");
    assert!(
        said.iter().all(|frame| !frame.middle && !frame.moving && HEIGHT - frame.bottom() < AT_THE_FOOT),
        "the first message does not take the field anywhere:\n{}",
        timeline(&frames)
    );
}

#[gpui_kit::test]
fn a_thread_that_was_started_with_a_line_of_resume_and_loads_with_nothing_in_it_keeps_its_field_at_the_foot_too(cx: &mut TestAppContext) {
    // build225 item 5 (C123, his hand check; taken under A544a as the recommended way). The test above is for a pane that was TOLD that it resumes
    // (`Terminal::resumes`); a Thread that was only STARTED with a line that says `--resume ID` (a tab that the window restored, a line that a person
    // typed) was not, and `States::went_back` let it go up to the middle once the agent said it was up and the session had nothing in it: the field
    // glided from the foot, where the wait for the session had it, to the middle, for nothing. `went_back` asks `thread_goes_back_to`, which reads
    // the line as well, so this Thread holds the foot as that one does, and the first message comes in over the field where it stands.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Line("omp-old"), vec![Event::Reset, hello(false, Some("omp-old"))]);
    let mut script = start(Some("omp-old"));
    told_none(&mut script, true);
    also(&mut script, 2000, vec![user("Begin with the tests."), Event::Started, Event::Working { doing: None, secs: 0 }]);
    let frames = play(cx, handle, &terminal, &view, script);
    let (empty, said): (Vec<Frame>, Vec<Frame>) = frames.iter().cloned().partition(|frame| frame.at < 2000);
    at_the_foot(&empty, "a Thread that was started with a line of --resume and loaded with nothing in it");
    assert!(
        empty.iter().filter(|frame| frame.at >= 1000).all(|frame| frame.line.contains("state \"plain\"") && frame.line.contains("wants_middle false")),
        "once it is up the room is the plain one, and it asks for no middle:\n{}",
        timeline(&frames)
    );
    assert!(!said.is_empty() && said.iter().all(|frame| !frame.middle && !frame.moving && HEIGHT - frame.bottom() < AT_THE_FOOT), "and the first message takes the field nowhere:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn a_thread_that_was_started_with_a_line_of_resume_and_whose_agent_names_another_session_is_a_new_thread_with_its_field_in_the_middle(cx: &mut TestAppContext) {
    // The other side of the same rule, which `went_back` has always had for a pane that was told: the agent says another session than the line asked
    // for (a `/new`), and the room is a new Thread's, with the field in the middle.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Line("omp-old"), vec![Event::Reset, hello(false, Some("omp-old"))]);
    let mut script = start(Some("omp-new"));
    told_none(&mut script, true);
    let frames = play(cx, handle, &terminal, &view, script);
    let last = frames.last().unwrap();
    assert!(last.middle, "a session that the line did not ask for is a new conversation, and its empty room has the field in the middle:\n{}", timeline(&frames));
}

// ---- 4. the first message that is not the person's --------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_first_message_that_cursio_says_for_the_person_is_a_message_and_brings_the_field_down_gliding(cx: &mut TestAppContext) {
    // The Manager mark sends nothing (`mark_manager` changes what is shown and `brief_manager` puts words on the line and never presses
    // Enter), so a Manager Thread has no first message of its own. A hand-off's brief is one: the window says it as soon as the agent is up
    // (`say_when_up`), and it stands in the Thread as any message does, which ends the empty room.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script = start(Some("omp-1"));
    also(&mut script, 1000, vec![user("Read the brief and begin."), Event::Started, Event::Working { doing: None, secs: 0 }]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&before(&frames, 1000), "while the agent starts");
    comes_down_gliding(&from(&frames, 1000), "a first message that the window said");
}

// ---- 5. a list that opens by itself ----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_long_list_of_commands_that_omp_tells_opens_no_list_and_moves_nothing(cx: &mut TestAppContext) {
    // A list of offers that reaches over the head puts the field down and keeps it down (`newroom::stand`). The commands that omp tells are
    // what a `/` lists, and a list opens only when the person types one: told by themselves, they open nothing.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script = start(Some("omp-1"));
    also(&mut script, 1000, vec![commands(160)]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&frames, "a Thread whose agent told 160 commands");
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).offering.is_none(), "no list of offers is open: it opens when something is typed, and not when commands are told");
        assert!(view.read(cx).open_list_height().is_none() && !view.read(cx).placing.menu, "and no menu of the footer is");
    })
    .unwrap();
}

// ---- 6. the program ends ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn an_omp_that_ends_has_no_empty_room_and_the_field_goes_where_the_band_stands(cx: &mut TestAppContext) {
    // `over`: the program is gone, which is something that went wrong in the room (a band stands in the place of the field).
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let mut script = start(Some("omp-1"));
    also(&mut script, 2000, vec![Event::Over]);
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&before(&frames, 2000), "before the program ends");
    let last = frames.last().unwrap();
    assert!(!last.middle && last.line.contains("over true"), "an omp that ended has no empty room:\n{}", timeline(&frames));
}

#[gpui_kit::test]
fn an_omp_that_ends_before_it_is_up_has_no_empty_room_either(cx: &mut TestAppContext) {
    // The program ended with a word of why before it said that it was up: the Thread that was starting is not starting any more.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let script: Vec<Moment> = vec![
        (0, Vec::new()),
        (300, answers()),
        (600, vec![note("omp exited with code 1", true), Event::Over]),
        (630, Vec::new()),
        (700, Vec::new()),
        (900, Vec::new()),
        (2000, Vec::new()),
    ];
    let frames = play(cx, handle, &terminal, &view, script);
    in_the_middle(&before(&frames, 600), "before the program ends");
    let last = frames.last().unwrap();
    assert!(!last.middle && last.line.contains("over true"), "an omp that ended before it was up has no empty room:\n{}", timeline(&frames));
}
