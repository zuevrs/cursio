//! Settings, Dictation: the test of the microphone, the language and the recognizer (`dictation_test.rs`). The Mac is `Fake` all through: no microphone is opened and nobody is asked, and what the
//! recognizer says is what a test sends into the channel that the page gave to it. What the card holds is read from the dump that scripts read. No word of the window and no look is pinned
//! here: what is held is what the card does, and what it does not do (it tells the shell nothing, writes nothing, and keeps no microphone open that it was not asked to).

use super::keyboard_page::touch;
use super::mac_only_rows::PretendWindows;
use super::welcome_settings::narrow;
use super::*;
use crate::screen::{MICROPHONE_PANE, SPEECH_PANE};
use crate::settings_ui::dictation_test::{LONGEST, MAIN_STOP, NOTHING};
use crate::settings_ui::permissions_page::Fake;
use crate::speech::{self, Access, Grant, Heard, Path};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// The Mac, saying `access` of the microphone and listening to a built-in one.
pub(super) fn mac(access: Access) -> Rc<RefCell<Fake>> {
    let fake = Fake::saying(crate::screen::Access::ALL, access, Some(2));
    fake.borrow_mut().input = Some("Built-in Microphone".to_string());
    fake
}

/// The page `Dictation`, opened over a window that was on another page, the Mac being `fake` from the moment the page opens. The window is tall, so that the whole page is in sight and a
/// press on a button of the card moves nothing.
pub(super) fn page(cx: &mut TestAppContext, config: &Config, fake: &Rc<RefCell<Fake>>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::General, config);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.permissions_system = Box::new(fake.clone());
            view.go(Page::Dictation, window, cx);
        })
    })
    .expect("the window is open");
    narrow(cx, handle, 900.0, 1400.0);
    (guard, handle, view)
}

/// How many things the window told the shell: the test tells it nothing, whatever it hears.
pub(super) fn told_to_the_shell(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<Cell<usize>>, gpui_kit::Subscription) {
    let count = Rc::new(Cell::new(0));
    let heard = count.clone();
    let listening = cx.update(|cx| cx.subscribe(view, move |_, _: &SettingsEvent, _| heard.set(heard.get() + 1)));
    (count, listening)
}

/// What the microphone or the recognizer says, into the channel that the page gave the Mac for the run that goes on.
pub(super) fn say(cx: &mut TestAppContext, fake: &Rc<RefCell<Fake>>, news: Heard) {
    let sink = fake.borrow().sinks.last().cloned().expect("the page gave the Mac a channel");
    sink.unbounded_send(news).expect("the channel of the run that goes on is open");
    cx.run_until_parked();
}

/// The window says of itself all that it says but the line of the test: what else moved is what the test touched that was not its own.
pub(super) fn rest(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().filter(|line| !line.trim_start().starts_with("dictation test:")).collect::<Vec<_>>().join("\n")
}

/// The line of the test, as a script reads it.
pub(super) fn line(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find(|line| line.trim_start().starts_with("dictation test:")).unwrap_or("").trim().to_string()
}

/// The clock of the test says it is `later` after now.
pub(super) fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, later: Duration) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.test_clock(Instant::now() + later, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The window comes back to the front: the system says it was not and then was.
pub(super) fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = gpui_kit::VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_page_that_opens_only_reads_the_mac_and_tells_how_the_voice_would_be_heard_before_anything_is_opened(cx: &mut TestAppContext) {
    let fake = mac(Access::Undecided);
    fake.borrow_mut().path = Path::Servers { local_wanted: true };
    let config = Config::parse("[voice]\non_device = true\nlanguage = \"ru-RU\"\n").unwrap();
    let (_guard, handle, view) = page(cx, &config, &fake);
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle"), "{now}");
    assert!(now.contains("path servers-not-installed"), "the way that the voice would go is said before a microphone is open: {now}");
    assert!(drawn(cx, handle).has("dictation-test-start"), "and the one thing to press is Start");
    let fake = fake.borrow();
    assert_eq!((fake.listened, fake.voice_asked), (0, 0), "a page that opens opens no microphone and asks no question");
    assert!(fake.asked.is_empty() && fake.opened.is_empty(), "and asks the Mac for nothing else");
    assert_eq!(fake.paths_asked.last(), Some(&("ru-RU".to_string(), true)), "the way is read for the language and the place of the voice that the settings say");
}

#[gpui_kit::test]
fn start_opens_the_microphone_where_macos_lets_cursio_listen_and_what_is_heard_stays_in_the_card(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    let (told, _listening) = told_to_the_shell(cx, &view);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("keep-me".to_string())));
    let before = rest(cx, &view);
    touch(cx, handle, &view, "dictation-test-start");
    assert_eq!((fake.borrow().listened, fake.borrow().voice_asked), (1, 0), "one microphone, and no question: macOS had said yes");
    assert!(line(cx, &view).starts_with("dictation test: listening"), "{}", line(cx, &view));
    assert!(drawn(cx, handle).has("dictation-test-stop"), "Start is Stop while it listens");
    say(cx, &fake, Heard::Level(0.6));
    say(cx, &fake, Heard::Words("fix the login".to_string()));
    let heard = line(cx, &view);
    assert!(heard.contains("words \"fix the login\"") && heard.contains("levels 1"), "{heard}");
    touch(cx, handle, &view, "dictation-test-stop");
    assert_eq!((fake.borrow().stops.get(), fake.borrow().cancels.get()), (1, 0), "Stop closes the microphone and has the last words given");
    say(cx, &fake, Heard::Said("Fix the login.".to_string()));
    let said_now = line(cx, &view);
    assert!(said_now.starts_with("dictation test: idle") && said_now.contains("words \"Fix the login.\""), "{said_now}");
    assert_eq!(fake.borrow().cancels.get(), 1, "the run is over: the microphone is let go of");
    assert_eq!(told.get(), 0, "nothing of it was told to the shell: no pane gets a word, no Thread a turn, no alert is shown");
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())), Some("keep-me".to_string()), "the clipboard is as it was");
    assert_eq!(rest(cx, &view), before, "and nothing else of the window moved: no field, no cursor, no selection, no sheet");
    assert!(fake.borrow().asked.is_empty() && fake.borrow().opened.is_empty(), "the Mac was asked for nothing but the microphone");
}

#[gpui_kit::test]
fn a_question_is_put_once_and_its_answer_opens_nothing_so_that_the_person_presses_start_again(cx: &mut TestAppContext) {
    let fake = mac(Access::Undecided);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    assert_eq!((fake.borrow().voice_asked, fake.borrow().listened), (1, 0), "macOS is asked, and no microphone is opened for the ask");
    assert!(line(cx, &view).starts_with("dictation test: asking"));
    // A press that is not a press: the button has become a wait, and the order of things lets a second one go.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.test_start(cx))).expect("the window is open");
    assert_eq!(fake.borrow().voice_asked, 1, "a question that is on the screen is not put again");
    fake.borrow_mut().microphone = Access::Ready;
    say(cx, &fake, Heard::Access(Ok(())));
    assert_eq!(fake.borrow().listened, 0, "the answer opens nothing");
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle") && now.contains("note allowed"), "{now}");
    touch(cx, handle, &view, "dictation-test-start");
    assert_eq!((fake.borrow().voice_asked, fake.borrow().listened), (1, 1), "the second press listens, and asks nothing more");
}

#[gpui_kit::test]
fn a_refusal_is_not_asked_again_and_the_way_to_the_right_pane_is_offered(cx: &mut TestAppContext) {
    let fake = mac(Access::Refused("The microphone is off for Cursio".to_string()));
    fake.borrow_mut().voice = Some(speech::Standing { microphone: Grant::Refused, ..speech::Standing::GIVEN });
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("dictation-test-open") && !boxes.has("dictation-test-start"), "where macOS said no the button is the way to the pane: {:?}", boxes.0.keys().filter(|name| name.contains("dictation-test")).collect::<Vec<_>>());
    touch(cx, handle, &view, "dictation-test-open");
    assert_eq!(fake.borrow().opened, [MICROPHONE_PANE], "the pane of the microphone, and no other");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.test_start(cx))).expect("the window is open");
    let fake_now = fake.borrow();
    assert_eq!((fake_now.voice_asked, fake_now.listened), (0, 0), "no question and no microphone for a thing that was refused: no loop of questions");
    assert!(fake_now.asked.is_empty());
    drop(fake_now);
    // The speech recognition is what is off: the pane is its own.
    fake.borrow_mut().voice = Some(speech::Standing { speech: Grant::Refused, ..speech::Standing::GIVEN });
    fake.borrow_mut().opened.clear();
    comes_back(cx, handle);
    drawn(cx, handle);
    touch(cx, handle, &view, "dictation-test-open");
    assert_eq!(fake.borrow().opened, [SPEECH_PANE]);
}

#[gpui_kit::test]
fn a_late_word_after_the_run_is_over_reaches_nobody_and_a_new_run_has_a_channel_of_its_own(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    let first = fake.borrow().sinks.last().cloned().expect("a channel");
    say(cx, &fake, Heard::Words("one".to_string()));
    say(cx, &fake, Heard::Failed("The microphone would not open".to_string()));
    let ended = line(cx, &view);
    assert!(ended.starts_with("dictation test: idle") && ended.contains("note failed") && ended.contains("words \"one\""), "{ended}");
    assert!(first.is_closed(), "the channel of a run that is over is closed: what the Mac's threads say after it is said to nobody");
    assert!(first.unbounded_send(Heard::Words("late".to_string())).is_err());
    touch(cx, handle, &view, "dictation-test-start");
    let second = fake.borrow().sinks.last().cloned().expect("a channel");
    assert!(!second.is_closed() && first.is_closed());
    assert!(line(cx, &view).contains("words \"\""), "a new run begins with an empty field: {}", line(cx, &view));
    assert!(first.unbounded_send(Heard::Said("later".to_string())).is_err());
    assert_eq!(fake.borrow().listened, 2);
}

#[gpui_kit::test]
fn leaving_the_page_ends_the_test_lets_go_of_the_microphone_and_forgets_the_words(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    say(cx, &fake, Heard::Words("something private".to_string()));
    let sink = fake.borrow().sinks.last().cloned().expect("a channel");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(fake.borrow().cancels.get(), 1, "the microphone is let go of when the page is left");
    assert!(sink.is_closed());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Dictation, window, cx))).expect("the window is open");
    drawn(cx, handle);
    let back = line(cx, &view);
    assert!(back.starts_with("dictation test: idle") && back.contains("words \"\""), "what was said is not there when the page comes back: {back}");
}

#[gpui_kit::test]
fn a_microphone_that_changes_or_a_leave_that_is_taken_back_ends_the_test_with_the_reason(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    say(cx, &fake, Heard::Words("half a sentence".to_string()));
    // Another input is the Mac's now (a headset was plugged in), and the window comes back to the front.
    fake.borrow_mut().input = Some("USB Headset".to_string());
    comes_back(cx, handle);
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle") && now.contains("note device"), "{now}");
    assert_eq!(fake.borrow().cancels.get(), 1);
    // The next run listens to the new one, and the leave is taken back while it goes on: the clock sees it.
    touch(cx, handle, &view, "dictation-test-start");
    assert!(line(cx, &view).contains("input USB Headset"), "{}", line(cx, &view));
    fake.borrow_mut().microphone = Access::Refused("The microphone is off for Cursio".to_string());
    fake.borrow_mut().voice = Some(speech::Standing { microphone: Grant::Refused, ..speech::Standing::GIVEN });
    after(cx, handle, &view, Duration::from_millis(300));
    let revoked = line(cx, &view);
    assert!(revoked.starts_with("dictation test: idle") && revoked.contains("note refused"), "{revoked}");
    assert_eq!(fake.borrow().cancels.get(), 2);
    assert_eq!(fake.borrow().voice_asked, 0, "a leave that was taken back is not asked for again");
}

#[gpui_kit::test]
fn silence_is_given_up_a_long_test_is_ended_and_the_last_words_are_not_awaited_for_ever(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    after(cx, handle, &view, NOTHING + Duration::from_secs(1));
    let quiet = line(cx, &view);
    assert!(quiet.starts_with("dictation test: idle") && quiet.contains("note nothing"), "{quiet}");
    assert_eq!(fake.borrow().cancels.get(), 1);
    touch(cx, handle, &view, "dictation-test-start");
    say(cx, &fake, Heard::Words("still talking".to_string()));
    after(cx, handle, &view, LONGEST + Duration::from_secs(1));
    assert!(line(cx, &view).starts_with("dictation test: finishing"), "{}", line(cx, &view));
    assert_eq!(fake.borrow().stops.get(), 1, "the audio ends at the longest");
    after(cx, handle, &view, LONGEST + Duration::from_secs(60));
    let ended = line(cx, &view);
    assert!(ended.starts_with("dictation test: idle") && ended.contains("words \"still talking\""), "{ended}");
    assert_eq!(fake.borrow().cancels.get(), 2, "and it does not wait for ever for words that are not coming");
}

#[gpui_kit::test]
fn a_microphone_that_will_not_open_says_why_and_is_not_tried_again_by_itself(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    fake.borrow_mut().listen_error = Some("There is no microphone to listen to".to_string());
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle") && now.contains("note failed"), "{now}");
    after(cx, handle, &view, Duration::from_secs(20));
    assert_eq!(fake.borrow().listened, 1, "one try for one press");
    assert!(drawn(cx, handle).has("dictation-test-start"), "and the button is there for another");
}

#[gpui_kit::test]
fn a_change_of_the_language_or_the_place_of_the_voice_ends_the_test_that_hears_in_it(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    let changed = Config::parse("[voice]\non_device = true\nlanguage = \"ru-RU\"\n").unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&changed, ThemeChoice::Auto, cx))).expect("the window is open");
    cx.run_until_parked();
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle") && now.contains("note setting"), "{now}");
    assert_eq!(fake.borrow().cancels.get(), 1);
    touch(cx, handle, &view, "dictation-test-start");
    #[cfg(target_os = "macos")]
    assert_eq!(fake.borrow().listened_in.last(), Some(&("ru-RU".to_string(), true)), "the new run hears in what the settings say now");
    assert_eq!(fake.borrow().paths_asked.last(), Some(&("ru-RU".to_string(), true)), "and the way of the voice is read again for it");
}

#[gpui_kit::test]
fn the_card_is_found_by_what_a_person_would_type_and_is_on_a_page_that_is_drawn_as_windows_draws_it_too(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    let title = tr!(crate::settings_ui::dictation_test::TITLE);
    for typed in ["test dictation", "microphone level", "try voice"] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(found.iter().any(|hit| hit.page == Page::Dictation && hit.title == title), "{typed:?} finds the card: {:?}", found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>());
    }
    // Mended to the NEW fact (a spoken conversation on a PC): a PC has recognizers of its own to try (`pc_voice`, `pc_dictation.rs` holds what its card says), so the card is on a page that is drawn
    // as Windows draws it, and the search offers it there.
    let _windows = PretendWindows::on();
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).expect("the window is open");
    let boxes = narrow(cx, handle, 900.0, 1400.0);
    assert!(boxes.has("dictation-test") && boxes.has("dictation-test-start"), "a PC has the card that tries its recognizers: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let found = cx.update(|cx| view.read(cx).found_rows("test dictation"));
    assert!(found.iter().any(|hit| hit.page == Page::Dictation && hit.title == title), "and the search offers it there");
}

#[gpui_kit::test]
fn in_a_narrow_window_the_card_keeps_its_buttons_whole_and_inside_it(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, _view) = page(cx, &Config::default(), &fake);
    for width in [860.0, 520.0] {
        let boxes = narrow(cx, handle, width, 1400.0);
        let card = boxes.at("dictation-test");
        for name in ["dictation-test-start", "dictation-test-clear"] {
            let control = boxes.at(name);
            assert!(control.x >= card.x - 0.5 && control.right() <= card.right() + 0.5, "{name} stands inside the card at {width}: {control:?} in {card:?}");
            assert!(control.h >= 24.0 && control.w >= 24.0, "{name} is a place that a hand can find: {control:?}");
        }
    }
}

#[gpui_kit::test]
fn a_test_opens_no_second_microphone_while_another_part_of_the_program_has_one_open(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    fake.borrow_mut().busy = true;
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    assert_eq!(fake.borrow().listened, 0, "Dictation or a conversation has the microphone: the test does not open another");
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle") && now.contains("note failed"), "{now}");
    // The other lets go of its microphone, and the next press listens.
    fake.borrow_mut().busy = false;
    touch(cx, handle, &view, "dictation-test-start");
    assert_eq!(fake.borrow().listened, 1);
    assert!(line(cx, &view).starts_with("dictation test: listening"), "{}", line(cx, &view));
}

/// A hand that stays on the keyboard: Tab comes to the one button of the test, Enter on it starts the test, and the keyboard is still on that stop when the button has become Stop.
#[gpui_kit::test]
fn tab_comes_to_the_button_of_the_test_and_one_stop_starts_it_and_ends_it(cx: &mut TestAppContext) {
    use super::rows_keyboard::{tab_to, tap};
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    assert!(tab_to(cx, handle, &view, MAIN_STOP, 80), "Tab comes to the button of the test");
    tap(cx, handle, "enter");
    assert_eq!(fake.borrow().listened, 1, "Enter on it starts the test");
    tap(cx, handle, "enter");
    assert_eq!(fake.borrow().stops.get(), 1, "Enter again, the keyboard being where it was, ends the test");
}
