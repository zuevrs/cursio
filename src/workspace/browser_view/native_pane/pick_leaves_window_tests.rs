//! His window after a pick, in a window of the test platform with a stand-in for the system's web view (his A1104, 2026-11-25: the second time that a window with ONE tab, a Browser pane with
//! no Thread and the tab list put away took no press outside the page after a pick; the first was his A1062f, which `pick_tests.rs` pins in a window of two tabs with the list shown). The set-up is
//! his: the buttons of the corner come only under the pointer (`chrome_when_list_away = "hover"`), the pick is made and the page has answered, and the foot says that the element was copied.
//! What must hold then is what holds with no pick at all: the pointer in the top band brings the pill, a press on its plus opens a tab, and so does the key of a new tab. Each of them stands
//! twice, with the pick and without it, so that a failure says which of the two it is. What the system's view does with a press is not here (the stand-in has no view): that is what the lines of
//! the window's log are for (`Host::facts`, `native_reconcile`), and the second half of this file says what they hold.
use super::*;
use crate::browser::native::model::TabId;
use crate::browser::native::pick as picker;
use crate::browser::native::{Go, Host};
use crate::config::{BrowserView, ChromeWhenListAway, TabsLayout};
use crate::palette::Command;
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Pixels, TestAppContext};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::time::Duration;

/// A place in the top band, where the pointer brings the pill.
const IN_THE_BAND: (f32, f32) = (40.0, 20.0);

/// A place over the page.
const ON_THE_PAGE: (f32, f32) = (600.0, 400.0);

/// What the stand-in says of itself for the log.
const STAND_FACTS: &str = "stand-in view with no container";

/// What the stand-in for the system's view was told, and who has the keyboard in it.
#[derive(Default)]
struct Told {
    /// What each page was told to run, in the order it was told: the page and the script.
    scripts: RefCell<Vec<(TabId, String)>>,
    placed: RefCell<Vec<Option<Bounds<Pixels>>>>,
    /// What the window said it believed, in the order it said it.
    believed: RefCell<Vec<String>>,
    /// Whether the page has the keyboard: it has it once it was given it, and not once it was asked to give it back.
    keyboard: Cell<bool>,
    /// What the window's own input took of the mouse, as the window told the host: presses, lifts and moves.
    presses: Cell<u32>,
    lifts: Cell<u32>,
    moves: Cell<u32>,
}

struct Stand(Rc<Told>);

impl Host for Stand {
    fn place(&self, _window: &mut Window, bounds: Option<Bounds<Pixels>>) {
        self.0.placed.borrow_mut().push(bounds);
    }
    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
    fn go(&self, _tab: TabId, _to: Go) {}
    fn zoom(&self, _tab: TabId, _zoom: f64) {}
    fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}
    fn script(&self, tab: TabId, source: &str) {
        self.0.scripts.borrow_mut().push((tab, source.to_string()));
    }
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, on: bool) {
        self.0.keyboard.set(on);
    }
    fn has_focus(&self) -> bool {
        self.0.keyboard.get()
    }
    fn clear_data(&self) {}
    fn facts(&self) -> Vec<String> {
        vec![STAND_FACTS.to_string()]
    }
    fn believes(&self, words: &str) {
        self.0.believed.borrow_mut().push(words.to_string());
    }
    fn took(&self, what: web::Took) {
        let count = match what {
            web::Took::Press => &self.0.presses,
            web::Took::Lift => &self.0.lifts,
            web::Took::Move => &self.0.moves,
        };
        count.set(count.get() + 1);
    }
}

/// The window lock of a test, and the pin of the motion clock: the process's flag for motion is put back when the test ends, well or not, and the clock of the widgets moves only by
/// `pass` and `settle_clock`, so how fast the machine is changes nothing.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// His window: one tab, which is a Browser with no Thread, the list put away, the corner's buttons coming under the pointer only, the keyboard with the page.
struct His {
    _held: Held,
    handle: AnyWindowHandle,
    ws: Entity<Workspace>,
    told: Rc<Told>,
}

/// What the system says about motion, as the window is told it (the flag is the process's: a test that turns it holds the window lock).
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Time passes for what eases in, and what was asked away from the window comes back.
fn settle_clock(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

fn his_window(cx: &mut TestAppContext) -> His {
    let clock = crate::widgets::step_clock_in_test();
    let (lock, handle, ws) = kit::window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.chrome_when_list_away = Some(ChromeWhenListAway::Hover);
        ws.sidebar.away = true;
        ws
    });
    let held = Held { _lock: lock, _clock: clock };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        // The window is in front, as in a real one.
        window.activate_window();
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    // The browser is being reached, as in the first moments of a window that wants it: nothing looks for the person's browser or starts one.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    // The window has no other tab: the Browser is its first.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let told = Rc::new(Told::default());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_stand_in(Rc::new(Stand(told.clone())), window, cx);
                ws.browser_edit_address(window, cx);
            })
        })
        .expect("the window is open");
    motion(cx, false);
    settle(cx, handle);
    // The scene opens the address field; Escape with no words typed gives the keyboard to the page, as it does for a person.
    cx.dispatch_keystroke(handle, Keystroke::parse("escape").expect("a key"));
    settle(cx, handle);
    His { _held: held, handle, ws, told }
}

fn read<R>(cx: &mut TestAppContext, ws: &Entity<Workspace>, f: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| f(ws.read(cx)))
}

fn tabs_now(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    read(cx, ws, |ws| ws.tabs.len())
}

fn pill_is_up(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    read(cx, ws, |ws| ws.sidebar.chrome.is_up())
}

/// Every control that a frame drew, with where it is (left, top, width, height).
fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    kit::spots(cx, handle, "")
}

fn middle_of(at: [f32; 4]) -> (f32, f32) {
    (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
}

fn here(x: f32, y: f32) -> gpui_kit::Point<Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// Events through the window's real input path, and a frame after them.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, events: Vec<PlatformInput>) {
    cx.update_window(handle, |_, window, cx| {
        for event in events {
            window.dispatch_event(event, cx);
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The pointer is at (`x`, `y`) of the window with no button down.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// A press and a lift of `button` at (`x`, `y`).
fn press_button_at(cx: &mut TestAppContext, handle: AnyWindowHandle, button: MouseButton, (x, y): (f32, f32)) {
    let position = here(x, y);
    send(
        cx,
        handle,
        vec![
            PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }),
            PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers: Modifiers::none(), click_count: 1 }),
        ],
    );
}

/// A press and a lift of the left button at (`x`, `y`).
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    press_button_at(cx, handle, MouseButton::Left, at);
}

fn tab_and_nonce(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (TabId, String) {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the pages are native");
        (native.current, native.nonce.clone())
    })
}

/// What the script of the pick says when an element was clicked in the page (`browser::native::pick::decode`).
fn the_page_says_an_element_was_picked(nonce: &str) -> String {
    the_page_says_a_pick(nonce, false)
}

/// The same with the Shift key held at the click, which picks one element and keeps the pick on.
fn the_page_says_a_pick(nonce: &str, shift: bool) -> String {
    serde_json::json!({
        "k": "pick", "nonce": nonce, "x": 40, "y": 60, "shift": shift, "vw": 900, "vh": 600,
        "node": {"nodeType": 1, "nodeName": "BUTTON", "localName": "button", "attributes": ["id", "buy"], "childNodeCount": 1,
                 "children": [{"nodeType": 3, "nodeName": "#text", "nodeValue": "Buy"}]},
        "quad": [10, 20, 210, 20, 210, 60, 10, 60], "role": "button", "name": "Buy", "reading": null
    })
    .to_string()
}

fn picker_is_on(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    read(cx, ws, |ws| ws.browser.annotate.is_on())
}

/// What the system tells the window, as the window hears it: the watch of presses on the page says `Pressed`, a page that asks for a window says `NewTab`.
fn the_system_tells(cx: &mut TestAppContext, his: &His, event: web::Event) {
    his.handle.update(cx, |_, window, cx| his.ws.update(cx, |ws, cx| ws.native_hear(event, window, cx))).expect("the window is open");
    settle(cx, his.handle);
}

/// The pick is turned on by the button of the head, as a person does it.
fn turn_the_pick_on(cx: &mut TestAppContext, his: &His) {
    let button = middle_of(names(cx, his.handle)["browser-annotate"]);
    point_at(cx, his.handle, button);
    kit::click(cx, his.handle, "browser-", "browser-annotate");
    assert!(picker_is_on(cx, &his.ws), "Select element turned the picker on");
}

/// What a page was told to run, in the order it was told.
fn scripts_of(his: &His, tab: TabId) -> Vec<String> {
    his.told.scripts.borrow().iter().filter(|(to, _)| *to == tab).map(|(_, source)| source.clone()).collect()
}

/// The pick as he made it: the pointer comes to the head's button and presses it, a press lands on the page (the watch of the system tells the window), the page answers that an element
/// was clicked, and the window says that it was copied.
fn pick_an_element(cx: &mut TestAppContext, his: &His) {
    turn_the_pick_on(cx, his);
    point_at(cx, his.handle, ON_THE_PAGE);
    press_at(cx, his.handle, ON_THE_PAGE);
    the_system_tells(cx, his, web::Event::Pressed);
    let (tab, nonce) = tab_and_nonce(cx, &his.ws);
    cx.update(|cx| his.ws.update(cx, |ws, cx| ws.native_script_said(tab, &the_page_says_an_element_was_picked(&nonce), cx)));
    settle(cx, his.handle);
    assert!(!picker_is_on(cx, &his.ws), "a click that is not Shift-clicked ends the picker");
    let said = read(cx, &his.ws, |ws| ws.browser.said.as_ref().map(|(said, _)| said.clone()));
    assert_eq!(said.as_deref(), Some(annotating::COPIED_ALONE), "the foot says that the element was copied and that there was no Thread to add it to");
    assert_eq!(his.told.scripts.borrow().last().map(|(_, source)| source.as_str()), Some(picker::STOP), "and the page was told to take the listeners of the pick off");
}

/// The pointer goes into the top band, away from where it was: the pill comes, with its two buttons.
fn bring_the_pill(cx: &mut TestAppContext, his: &His) -> BTreeMap<String, [f32; 4]> {
    // A pointer that went down over the page and the panes first, as a hand comes back from the page.
    point_at(cx, his.handle, ON_THE_PAGE);
    settle_clock(cx);
    assert!(!pill_is_up(cx, &his.ws), "the pill is away while the pointer is over the page");
    point_at(cx, his.handle, IN_THE_BAND);
    let seen = names(cx, his.handle);
    assert!(pill_is_up(cx, &his.ws), "the pointer in the top band brought the pill: {seen:?}");
    for name in ["chrome-pill", "chrome-pill-buttons", "side-show", "new-tab"] {
        assert!(seen.contains_key(name), "{name} is drawn with the pill: {seen:?}");
    }
    seen
}

fn a_press_on_the_plus_of_the_pill_opens_a_tab(cx: &mut TestAppContext, pick: bool) {
    let his = his_window(cx);
    assert_eq!(tabs_now(cx, &his.ws), 1, "his window has one tab");
    assert!(read(cx, &his.ws, |ws| ws.sidebar.away && ws.sidebar.chrome.applies()), "its list is away and its buttons come under the pointer only");
    assert!(his.told.keyboard.get(), "the page has the keyboard");
    if pick {
        pick_an_element(cx, &his);
    }
    let seen = bring_the_pill(cx, &his);
    press_at(cx, his.handle, middle_of(seen["new-tab"]));
    assert_eq!(tabs_now(cx, &his.ws), 2, "a press on the plus of the pill opened a tab (after a pick: {pick})");
}

fn the_key_of_a_new_tab_opens_a_tab(cx: &mut TestAppContext, pick: bool) {
    let his = his_window(cx);
    assert_eq!(tabs_now(cx, &his.ws), 1, "his window has one tab");
    if pick {
        pick_an_element(cx, &his);
    }
    cx.dispatch_keystroke(his.handle, Keystroke::parse("cmd-t").expect("a key"));
    settle(cx, his.handle);
    assert_eq!(tabs_now(cx, &his.ws), 2, "the key of a new tab opened a tab (after a pick: {pick})");
}

#[gpui_kit::test]
fn with_no_pick_a_press_on_the_plus_of_the_pill_opens_a_tab(cx: &mut TestAppContext) {
    a_press_on_the_plus_of_the_pill_opens_a_tab(cx, false);
}

#[gpui_kit::test]
fn after_a_pick_the_pointer_in_the_top_band_brings_the_pill_and_a_press_on_its_plus_opens_a_tab(cx: &mut TestAppContext) {
    a_press_on_the_plus_of_the_pill_opens_a_tab(cx, true);
}

/// While the pick is on nothing of the window's own is held: the pointer in the top band brings the pill and its plus opens a tab, as it does with no pick.
#[gpui_kit::test]
fn while_the_pick_is_on_a_press_on_the_plus_of_the_pill_opens_a_tab(cx: &mut TestAppContext) {
    let his = his_window(cx);
    turn_the_pick_on(cx, &his);
    let seen = bring_the_pill(cx, &his);
    press_at(cx, his.handle, middle_of(seen["new-tab"]));
    assert_eq!(tabs_now(cx, &his.ws), 2, "a press on the plus of the pill opened a tab while the pick was on");
}

#[gpui_kit::test]
fn with_no_pick_the_key_of_a_new_tab_opens_a_tab(cx: &mut TestAppContext) {
    the_key_of_a_new_tab_opens_a_tab(cx, false);
}

#[gpui_kit::test]
fn after_a_pick_the_key_of_a_new_tab_opens_a_tab(cx: &mut TestAppContext) {
    the_key_of_a_new_tab_opens_a_tab(cx, true);
}

/// Other things that a page does and that must leave the window's own controls as they were: a page that asks for a window of its own (`window.open`, a link with a target) gets a tab of the
/// Browser, a press of the right button on the page (which the system answers with a menu that the window cannot see) is only a press, and in both the plus of the pill still opens a tab.
#[gpui_kit::test]
fn after_a_page_asked_for_a_window_the_plus_of_the_pill_still_opens_a_tab(cx: &mut TestAppContext) {
    let his = his_window(cx);
    pick_an_element(cx, &his);
    let (tab, _) = tab_and_nonce(cx, &his.ws);
    the_system_tells(cx, &his, web::Event::NewTab { from: tab, url: "https://example.org/".to_string() });
    let pages = read(cx, &his.ws, |ws| ws.browser.native.as_ref().map_or(0, |native| native.tabs.len()));
    assert_eq!(pages, 2, "the page's window is a second tab of the Browser");
    assert_eq!(tabs_now(cx, &his.ws), 1, "and the window has no tab more");
    let seen = bring_the_pill(cx, &his);
    press_at(cx, his.handle, middle_of(seen["new-tab"]));
    assert_eq!(tabs_now(cx, &his.ws), 2, "the plus of the pill opened a tab of the window");
}

#[gpui_kit::test]
fn after_a_press_of_the_right_button_on_the_page_the_plus_of_the_pill_still_opens_a_tab(cx: &mut TestAppContext) {
    let his = his_window(cx);
    pick_an_element(cx, &his);
    press_button_at(cx, his.handle, MouseButton::Right, ON_THE_PAGE);
    the_system_tells(cx, &his, web::Event::Pressed);
    let seen = bring_the_pill(cx, &his);
    press_at(cx, his.handle, middle_of(seen["new-tab"]));
    assert_eq!(tabs_now(cx, &his.ws), 2, "the plus of the pill opened a tab after a press of the right button on the page");
}

/// What the window's own input takes of the mouse is told to the host, one count for each press, lift and move, whatever the window does with them: the lines of the log put these beside what the
/// system sent, and a window whose input took nothing while the system sent presses is the one that does not hear.
#[gpui_kit::test]
fn the_host_is_told_what_the_windows_input_took_of_the_mouse(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let (presses, lifts, moves) = (his.told.presses.get(), his.told.lifts.get(), his.told.moves.get());
    point_at(cx, his.handle, ON_THE_PAGE);
    assert_eq!(his.told.moves.get() - moves, 1, "one move was taken");
    press_at(cx, his.handle, ON_THE_PAGE);
    assert_eq!(his.told.presses.get() - presses, 1, "one press was taken");
    assert_eq!(his.told.lifts.get() - lifts, 1, "one lift was taken");
}

/// A pick that is on belongs to the page that was in front. When another page is brought in front (a page that asked for a window of its own, a tab of the Browser chosen) the window lets go of the pick,
/// and the next frame speaks only to the page that is in front now, so the page that was left was never told to take the listeners of the pick off: it kept swallowing its mouse and its keys the next
/// time it was shown, with the window sure that nothing was picked.
#[gpui_kit::test]
fn a_page_that_the_pick_was_on_in_is_told_to_end_it_when_a_page_of_its_own_asking_comes_in_front(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let (first, _) = tab_and_nonce(cx, &his.ws);
    turn_the_pick_on(cx, &his);
    assert!(!scripts_of(&his, first).is_empty(), "the page was told to start the pick");
    the_system_tells(cx, &his, web::Event::NewTab { from: first, url: "https://example.org/".to_string() });
    let (second, _) = tab_and_nonce(cx, &his.ws);
    assert_ne!(second, first, "the page that asked for a window is in front");
    assert_eq!(scripts_of(&his, first).last().map(String::as_str), Some(picker::STOP), "the page that was left was told to take the listeners of the pick off");
}

#[gpui_kit::test]
fn a_page_that_the_pick_was_on_in_is_told_to_end_it_when_another_tab_of_the_browser_is_chosen(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let (first, _) = tab_and_nonce(cx, &his.ws);
    the_system_tells(cx, &his, web::Event::NewTab { from: first, url: "https://example.org/".to_string() });
    let (second, _) = tab_and_nonce(cx, &his.ws);
    let choose = |cx: &mut TestAppContext, tab: TabId| {
        his.handle.update(cx, |_, window, cx| his.ws.update(cx, |ws, cx| ws.native_select_tab(tab, window, cx))).expect("the window is open");
        settle(cx, his.handle);
    };
    choose(cx, first);
    turn_the_pick_on(cx, &his);
    let started = scripts_of(&his, first).len();
    choose(cx, second);
    assert_eq!(scripts_of(&his, first).len(), started + 1, "the page that was left was told one thing more");
    assert_eq!(scripts_of(&his, first).last().map(String::as_str), Some(picker::STOP), "and it is to take the listeners of the pick off");
}

/// What the window wrote for its log from the `from`th line on.
fn written_since(from: usize) -> Vec<String> {
    window_said().into_iter().skip(from).collect()
}

/// The window's log, which is how his next window tells its own state: a pick writes its lines when it is turned on and when it is over, each with what the window believed and what the host
/// says, and a line holds nothing of the page (no address, no title, no text).
#[gpui_kit::test]
fn a_pick_writes_its_lines_when_it_is_turned_on_and_when_it_is_over(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let before = window_said().len();
    pick_an_element(cx, &his);
    let lines = written_since(before);
    assert_eq!(lines.len(), 4, "two lines when the pick is turned on and two when it is over, and nothing else: {lines:?}");
    assert!(lines[0].starts_with("pick on:") && lines[1].starts_with("pick on:"), "{lines:?}");
    assert!(lines[2].starts_with("pick off:") && lines[3].starts_with("pick off:"), "{lines:?}");
}

#[gpui_kit::test]
fn the_lines_of_a_pick_say_what_the_window_believed_and_what_the_host_says_and_nothing_of_the_page(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let before = window_said().len();
    pick_an_element(cx, &his);
    let lines = written_since(before);
    assert!(lines[0].contains("the window believes pick yes and the page's script yes, page drawn yes"), "the window's own words at the start: {lines:?}");
    assert!(lines[0].contains("the window counts itself in front yes"), "and whether it counts itself in front, which is what the pill of the corner asks: {lines:?}");
    assert!(lines[1].contains(STAND_FACTS), "what the host says: {lines:?}");
    assert!(lines[2].contains("the window believes pick no and the page's script no, page drawn yes"), "the window's own words at the end: {lines:?}");
    assert!(lines[3].contains(STAND_FACTS), "{lines:?}");
    for line in &lines {
        for page in ["example.com", "https", "Buy", "buy", "BUTTON", "button", "nonce"] {
            assert!(!line.contains(page), "a line of the log holds nothing of the page ({page}): {line}");
        }
        assert!(line.len() <= 480, "a line is short enough for the log to keep it whole: {line}");
    }
    // The host is told what the window believes before a line is written with it, and again when it changes: a line of its own about a press would otherwise say the state of an earlier frame.
    let believed = his.told.believed.borrow().clone();
    assert!(believed.iter().any(|words| words.contains("pick yes")), "the host was told that the window picks: {believed:?}");
    assert!(believed.last().is_some_and(|words| words.contains("pick no")), "and that it does not any more: {believed:?}");
}

// ---- a press that ends the pick ---------------------------------------------------------------------------------------

/// What the foot of the card says now, if it says anything.
fn the_foot_says(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    read(cx, ws, |ws| ws.browser.said.as_ref().map(|(said, _)| said.clone()))
}

/// The page answers that an element was clicked, with the Shift key held or not.
fn the_page_answers_a_pick(cx: &mut TestAppContext, his: &His, shift: bool) {
    let (tab, nonce) = tab_and_nonce(cx, &his.ws);
    cx.update(|cx| his.ws.update(cx, |ws, cx| ws.native_script_said(tab, &the_page_says_a_pick(&nonce, shift), cx)));
    settle(cx, his.handle);
}

/// The pointer comes to the head's button and presses it.
fn press_the_pick_button(cx: &mut TestAppContext, his: &His) {
    let button = middle_of(names(cx, his.handle)["browser-annotate"]);
    point_at(cx, his.handle, button);
    kit::click(cx, his.handle, "browser-", "browser-annotate");
    settle(cx, his.handle);
}

/// A press on one of the window's own controls, which is not the page and not the pick button: the show of the list, which the pill brings under the pointer.
fn press_a_control_of_the_window(cx: &mut TestAppContext, his: &His) {
    let seen = bring_the_pill(cx, his);
    press_at(cx, his.handle, middle_of(seen["side-show"]));
    settle(cx, his.handle);
}

/// What the person does while a pick is on and the page does not answer: he uses the window. A press on one of its controls (the page is not the window's to press: the system takes those)
/// ends the pick, as Escape does, so the pick is never left on behind a window that does something else. The page is told to take the listeners of the pick off, the foot says that it stopped, and
/// the window's log says why, which is how the next window of his tells whether it was this press or something else that ended it.
#[gpui_kit::test]
fn while_the_pick_is_on_a_press_on_a_control_of_the_window_ends_it_and_says_so(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let before = window_said().len();
    turn_the_pick_on(cx, &his);
    let (first, _) = tab_and_nonce(cx, &his.ws);
    press_a_control_of_the_window(cx, &his);
    assert!(!picker_is_on(cx, &his.ws), "a press on a control of the window ended the pick");
    assert_eq!(the_foot_says(cx, &his.ws).as_deref(), Some(annotating::STOPPED_ELSEWHERE), "the foot says that it stopped");
    assert_eq!(scripts_of(&his, first).last().map(String::as_str), Some(picker::STOP), "and the page was told to take the listeners of the pick off");
    let lines = written_since(before);
    assert!(lines.iter().any(|line| line == pick_elsewhere::ENDED_BY_A_PRESS), "the log says what ended it: {lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("pick off:")), "and the pick's own end is written as it was: {lines:?}");
}

/// A press on the button that is lit is the person's own end of the pick: it ends once, says nothing of a press elsewhere, and does not hold the pick off, so the next press on it turns the pick
/// on again (the two never fight over the state).
#[gpui_kit::test]
fn a_press_on_the_button_that_is_lit_ends_the_pick_once_and_the_next_one_turns_it_on_again(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let before = window_said().len();
    turn_the_pick_on(cx, &his);
    press_the_pick_button(cx, &his);
    assert!(!picker_is_on(cx, &his.ws), "the button that is lit ended the pick");
    assert_ne!(the_foot_says(cx, &his.ws).as_deref(), Some(annotating::STOPPED_ELSEWHERE), "its own end is not said to be a press elsewhere");
    assert!(!written_since(before).iter().any(|line| line.contains("press outside")), "and the log does not say so");
    press_the_pick_button(cx, &his);
    assert!(picker_is_on(cx, &his.ws), "the next press on the button turned the pick on again: nothing held it off");
    press_the_pick_button(cx, &his);
    assert!(!picker_is_on(cx, &his.ws), "and the one after it ended it again");
}

/// What a press on the page is: the system's, not the window's. The stand-in sends the window the press that the page got, and the pick stays on; a Shift-click picks an element and keeps it on, and
/// so does the next; the click without Shift picks the last and ends it. A press elsewhere ends a pick that Shift kept on, as it ends one that nothing picked yet.
#[gpui_kit::test]
fn a_press_on_the_page_and_a_shift_click_leave_the_pick_on_and_a_press_elsewhere_ends_it(cx: &mut TestAppContext) {
    let his = his_window(cx);
    turn_the_pick_on(cx, &his);
    point_at(cx, his.handle, ON_THE_PAGE);
    press_at(cx, his.handle, ON_THE_PAGE);
    the_system_tells(cx, &his, web::Event::Pressed);
    assert!(picker_is_on(cx, &his.ws), "a press on the page is the page's: the pick stays on");
    the_page_answers_a_pick(cx, &his, true);
    assert!(picker_is_on(cx, &his.ws), "a Shift-click picks an element and the pick stays on");
    point_at(cx, his.handle, ON_THE_PAGE);
    press_at(cx, his.handle, ON_THE_PAGE);
    the_system_tells(cx, &his, web::Event::Pressed);
    the_page_answers_a_pick(cx, &his, true);
    assert!(picker_is_on(cx, &his.ws), "so does the next one, with the presses on the page between them");
    press_a_control_of_the_window(cx, &his);
    assert!(!picker_is_on(cx, &his.ws), "a press on a control of the window ended the pick that Shift had kept on");
    assert_eq!(the_foot_says(cx, &his.ws).as_deref(), Some(annotating::STOPPED_ELSEWHERE), "and the foot says that it stopped");
    turn_the_pick_on(cx, &his);
    the_page_answers_a_pick(cx, &his, false);
    assert!(!picker_is_on(cx, &his.ws), "a click that is not Shift-clicked ends the pick");
}

/// With no pick on, a press on the window's own controls is what it always was: nothing is said of a pick.
#[gpui_kit::test]
fn with_no_pick_a_press_on_a_control_of_the_window_says_nothing_of_a_pick(cx: &mut TestAppContext) {
    let his = his_window(cx);
    let before = window_said().len();
    press_a_control_of_the_window(cx, &his);
    assert!(!picker_is_on(cx, &his.ws), "no pick was turned on");
    assert_ne!(the_foot_says(cx, &his.ws).as_deref(), Some(annotating::STOPPED_ELSEWHERE), "the foot says nothing of a pick that was not on");
    assert!(written_since(before).is_empty(), "and the log has no line of one: {:?}", written_since(before));
}
