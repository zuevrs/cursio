//! A comment pick that is cut short while the page is asked whether it hid its fields (`picker::shot_verdict`) or while its picture is awaited (`visual::comment`). The page's word and the picture
//! come from the system's web view, which a test cannot make, so the stand-in of `visual_html_live` says nothing, says it late or says it for a pick that is over, at the moment that a test chooses,
//! and the watch of the page (`inline::tick`) is run at instants that a test hands it: nothing here waits for a clock. What these read is that a pick that cannot go on ends and gives the fields
//! back, that no picture is asked for or kept without the page's yes for THIS pick, that what comes for a pick that is over is none of the next one's, and that after each of them the chip, the
//! pictures that were kept and the words are as they were and a new pick goes through.

use super::*;
use crate::chat_ui::visual::html;

/// What a pick is waiting for when something interrupts it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Awaiting {
    /// A click on an element of the page.
    Click,
    /// The page's word that it hid its fields.
    Word,
    /// The picture.
    Picture,
}

/// How a page is cut.
#[derive(Clone, Copy, Debug)]
enum Cut {
    /// It says nothing for as long as it may.
    Silence,
    /// Its process ends.
    Crash,
}

/// What the pick script says at Escape.
pub(super) fn end_message(nonce: &str) -> String {
    json!({"k": "end", "nonce": nonce}).to_string()
}

/// A picture that is not the one before it: the same bytes are the same file, and a file stands in the words once.
pub(super) fn picture(n: u8) -> Vec<u8> {
    let mut bytes = PNG.to_vec();
    bytes.push(n);
    bytes
}

/// What the page's watch script says each time it tells that it is alive.
fn beat() -> Said {
    Said::Beat { height: 200.0, refused: 0, last: None }
}

/// The word of the pick that began last, read from the newest script that begins one.
pub(super) fn latest_nonce(stub: &seam::Stub) -> String {
    let scripts = stub.scripts.borrow();
    let (_, begun) = scripts.iter().rev().find(|(_, source)| source.contains("\"nonce\":\"")).unwrap_or_else(|| panic!("a pick was begun: {scripts:?}"));
    nonce_of(begun)
}

/// How many scripts the page's view was given, and how many pictures it was asked for.
pub(super) fn counts(stub: &seam::Stub) -> (usize, usize) {
    (stub.scripts.borrow().len(), stub.shots.borrow().len())
}

/// What the page's view was given after the first `sent` scripts.
pub(super) fn told_since(stub: &seam::Stub, sent: usize) -> Vec<String> {
    stub.scripts.borrow()[sent..].iter().map(|(_, source)| source.clone()).collect()
}

/// The clock of these tests: an instant that is `by` from now. Nothing waits for it: the watch of the page is handed the instant that it would read when that long had gone by.
fn later(by: Duration) -> Instant {
    Instant::now().checked_add(by).expect("an instant that far ahead")
}

/// The watch of the page, run as at `at`.
fn watch_at(cx: &mut TestAppContext, handle: AnyWindowHandle, at: Instant) {
    let number = window_number(cx, handle);
    cx.update_window(handle, |_, _, cx| inline::tick(number, at, cx)).unwrap();
}

/// A pick that is on and waits for `awaiting`; its word is what comes back. Shift is held at the click, so that the page is still pointed at while the fields or the picture are waited for.
fn waiting(cx: &mut TestAppContext, handle: AnyWindowHandle, stub: &seam::Stub, key: inline::Key, id: usize, awaiting: Awaiting) -> String {
    press(cx, handle, &pill_of(id));
    let nonce = latest_nonce(stub);
    if awaiting != Awaiting::Click {
        hear(cx, handle, stub, key, Said::Picked(click_message(&nonce, true)));
    }
    if awaiting == Awaiting::Picture {
        hear(cx, handle, stub, key, Said::Picked(masked_message(&nonce, true)));
    }
    nonce
}

/// A pick from the press of the pill to the picture in the words, with no Shift: what shows, after an interruption, that a new pick goes through. `n` makes its picture its own.
pub(super) fn a_whole_pick(cx: &mut TestAppContext, handle: AnyWindowHandle, stub: &seam::Stub, key: inline::Key, id: usize, n: u8) {
    press(cx, handle, &pill_of(id));
    let nonce = latest_nonce(stub);
    hear(cx, handle, stub, key, Said::Picked(click_message(&nonce, false)));
    hear(cx, handle, stub, key, Said::Picked(masked_message(&nonce, true)));
    hear(cx, handle, stub, key, Said::Shot(Some(picture(n))));
    assert!(!inline::picking(key), "a click without Shift ends the pick when its picture is in");
}

fn escape_ends_the_pick(cx: &mut TestAppContext, awaiting: Awaiting) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    // A picture that was kept before: it, the chip of its element and the words are what an interrupted pick must not lose.
    a_whole_pick(cx, handle, &stub, key, id, 1);
    assert_eq!((annotations(cx, &view), pictures_in_words(cx, &view)), (vec![1], 1));
    let nonce = waiting(cx, handle, &stub, key, id, awaiting);
    assert!(inline::picking(key), "the pick waits ({awaiting:?})");
    let (sent, asked) = counts(&stub);
    hear(cx, handle, &stub, key, Said::Picked(end_message(&nonce)));
    assert!(
        !inline::picking(key),
        "Escape in the page ends the pick whatever it waits for ({awaiting:?}): the page has stopped pointing, and a pick that went on would be lit with nothing to click"
    );
    // What was hidden for a picture is given back first and the page is told to stop; where nothing was hidden, only the second.
    let expected = if awaiting == Awaiting::Click { vec![picker::STOP] } else { vec![picker::SHOT_UNMASK, picker::STOP] };
    let told = told_since(&stub, sent);
    assert_eq!(told, expected, "({awaiting:?})");
    // What comes after is none of a pick that is over: no picture is asked for, none is kept, nothing more is asked of the page.
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(2))));
    assert_eq!(counts(&stub), (sent + told.len(), asked), "({awaiting:?})");
    assert_eq!(pictures_in_words(cx, &view), 1, "the picture that was kept before is the only one ({awaiting:?})");
    let words = words_of(cx, &view);
    assert!(words.starts_with("Look.") && words.matches(inline_media::CHIP_WORDS).count() == 1, "the words are as they were: {words:?}");
    // What was clicked stays a chip, and a new pick goes through on a page that was given its fields back.
    let clicked = awaiting != Awaiting::Click;
    assert_eq!(annotations(cx, &view).len(), if clicked { 2 } else { 1 }, "({awaiting:?})");
    a_whole_pick(cx, handle, &stub, key, id, 3);
    assert_eq!(pictures_in_words(cx, &view), 2, "a new pick goes through, and its picture stands with the first ({awaiting:?})");
    assert_eq!(annotations(cx, &view).len(), if clicked { 3 } else { 2 }, "({awaiting:?})");
}

#[gpui_kit::test]
fn escape_in_the_page_ends_a_pick_that_has_not_clicked_yet(cx: &mut TestAppContext) {
    escape_ends_the_pick(cx, Awaiting::Click);
}

#[gpui_kit::test]
fn escape_in_the_page_ends_a_pick_while_the_fields_are_asked_about_and_gives_them_back(cx: &mut TestAppContext) {
    escape_ends_the_pick(cx, Awaiting::Word);
}

#[gpui_kit::test]
fn escape_in_the_page_ends_a_pick_while_its_picture_is_awaited_and_the_picture_is_let_go_of(cx: &mut TestAppContext) {
    escape_ends_the_pick(cx, Awaiting::Picture);
}

fn cut_page(cx: &mut TestAppContext, awaiting: Awaiting, cut: Cut) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    a_whole_pick(cx, handle, &stub, key, id, 1);
    let nonce = waiting(cx, handle, &stub, key, id, awaiting);
    let (sent, asked) = counts(&stub);
    let stop = match cut {
        Cut::Silence => {
            // The page has told nothing for less than it may be silent: it is waited for, with nothing asked of it and nothing given back.
            watch_at(cx, handle, later(html::FIRST_BEAT_WITHIN - Duration::from_secs(6)));
            assert!(inline::picking(key) && inline::stopped(key).is_none(), "a page that was quiet for less than it may be is waited for ({awaiting:?})");
            assert_eq!(counts(&stub), (sent, asked));
            // Past it the page is cut.
            watch_at(cx, handle, later(html::FIRST_BEAT_WITHIN + Duration::from_secs(1)));
            Stop::Silent
        }
        Cut::Crash => {
            hear(cx, handle, &stub, key, Said::Crashed);
            Stop::Crashed
        }
    };
    assert_eq!(inline::stopped(key), Some(stop), "({awaiting:?}, {cut:?})");
    assert_eq!(*stub.closed.borrow(), vec![key], "its view is let go of, and what was hidden in it goes with it ({awaiting:?}, {cut:?})");
    assert!(!inline::picking(key), "and the pick goes with the page ({awaiting:?}, {cut:?})");
    // A word and a picture that come late, from a view that is gone, ask for nothing and are not kept.
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(2))));
    assert_eq!(counts(&stub), (sent, asked), "nothing is asked of a page that is gone ({awaiting:?}, {cut:?})");
    assert_eq!(pictures_in_words(cx, &view), 1, "no picture of it is kept; the one before stays ({awaiting:?}, {cut:?})");
    assert_eq!(annotations(cx, &view), [1, 2], "the element that was clicked stays a chip that can be commented on ({awaiting:?}, {cut:?})");
    let words = words_of(cx, &view);
    assert!(words.starts_with("Look.") && words.matches(inline_media::CHIP_WORDS).count() == 1, "the words are as they were: {words:?}");
}

#[gpui_kit::test]
fn a_page_that_goes_silent_while_the_fields_are_asked_about_is_cut_and_its_pick_goes_with_it(cx: &mut TestAppContext) {
    cut_page(cx, Awaiting::Word, Cut::Silence);
}

#[gpui_kit::test]
fn a_page_that_goes_silent_while_its_picture_is_awaited_is_cut_and_the_picture_is_let_go_of(cx: &mut TestAppContext) {
    cut_page(cx, Awaiting::Picture, Cut::Silence);
}

#[gpui_kit::test]
fn a_page_that_crashes_while_the_fields_are_asked_about_ends_its_pick(cx: &mut TestAppContext) {
    cut_page(cx, Awaiting::Word, Cut::Crash);
}

#[gpui_kit::test]
fn a_page_that_crashes_while_its_picture_is_awaited_ends_its_pick_and_the_picture_is_let_go_of(cx: &mut TestAppContext) {
    cut_page(cx, Awaiting::Picture, Cut::Crash);
}

#[gpui_kit::test]
fn a_live_page_that_does_not_say_is_waited_for_and_one_press_gives_the_fields_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    a_whole_pick(cx, handle, &stub, key, id, 1);
    let nonce = waiting(cx, handle, &stub, key, id, Awaiting::Word);
    let before = counts(&stub);
    // The page is alive: it tells its height as often as it should, and says nothing of its fields. While it does, the watch has no reason to cut it, and the pick waits with nothing asked and
    // nothing given back, which is the safe side: the fields stay hidden and no picture is made.
    hear(cx, handle, &stub, key, beat());
    watch_at(cx, handle, later(html::SILENT_FOR - Duration::from_secs(3)));
    hear(cx, handle, &stub, key, beat());
    watch_at(cx, handle, later(html::SILENT_FOR - Duration::from_secs(3)));
    assert!(inline::picking(key) && inline::stopped(key).is_none(), "a page that is alive is not cut, and its pick waits");
    assert_eq!(counts(&stub), before, "nothing is asked of it, and nothing is given back");
    // The person ends it: one press gives the fields back and tells the page to stop, whatever it never said.
    press(cx, handle, &pill_of(id));
    assert!(!inline::picking(key), "a press ends the pick, whatever is awaited");
    assert_eq!(told_since(&stub, before.0), [picker::SHOT_UNMASK, picker::STOP]);
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(counts(&stub), (before.0 + 2, before.1), "a word that comes after asks for nothing");
    // A new pick goes through, with the first picture and the chips where they were.
    a_whole_pick(cx, handle, &stub, key, id, 3);
    assert_eq!(pictures_in_words(cx, &view), 2);
    assert_eq!(annotations(cx, &view).len(), 3);
}

#[gpui_kit::test]
fn a_word_and_a_picture_that_come_late_are_read_while_the_page_is_alive(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = waiting(cx, handle, &stub, key, id, Awaiting::Word);
    hear(cx, handle, &stub, key, beat());
    watch_at(cx, handle, later(html::SILENT_FOR - Duration::from_secs(3)));
    assert!(inline::picking(key) && stub.shots.borrow().is_empty(), "the word has not come, and no picture is asked for");
    // The word comes late: the picture is asked for then.
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(*stub.shots.borrow(), [(key, [10.0, 20.0, 200.0, 40.0])], "the picture is asked for once, when the page said yes");
    hear(cx, handle, &stub, key, beat());
    watch_at(cx, handle, later(html::SILENT_FOR - Duration::from_secs(3)));
    assert!(inline::picking(key) && pictures_in_words(cx, &view) == 0, "the picture has not come, and the pick waits");
    // The picture comes late: it is kept, and what was hidden is given back.
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1, "the picture stands in the words");
    assert_eq!(stub.scripts.borrow().last().map(|(_, source)| source.as_str()), Some(picker::SHOT_UNMASK), "and the fields are shown again");
    assert!(inline::picking(key), "Shift is held: the page is still pointed at");
}

fn replaced_pick(cx: &mut TestAppContext, awaiting: Awaiting) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let first = waiting(cx, handle, &stub, key, id, awaiting);
    // The person stops it, and begins another.
    press(cx, handle, &pill_of(id));
    assert!(!inline::picking(key), "a press ends the pick ({awaiting:?})");
    let (unmask, stop) = last_two(&stub);
    assert_eq!((unmask.as_str(), stop.as_str()), (picker::SHOT_UNMASK, picker::STOP), "what was hidden is given back before the page is told to stop ({awaiting:?})");
    press(cx, handle, &pill_of(id));
    assert!(inline::picking(key), "the page can be pointed at again ({awaiting:?})");
    let second = latest_nonce(&stub);
    assert_ne!(first, second, "a pick has a word of its own");
    let before = counts(&stub);
    // What the first was waiting for comes now: it is none of the second's, which has not clicked yet.
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&first, true)));
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(counts(&stub), before, "nothing is asked of the page by what the first pick was waiting for ({awaiting:?})");
    assert_eq!(pictures_in_words(cx, &view), 0, "and no picture of it is kept ({awaiting:?})");
    assert!(inline::picking(key), "the second pick is still on, for the person's own click ({awaiting:?})");
    // The second goes through on its own word.
    hear(cx, handle, &stub, key, Said::Picked(click_message(&second, false)));
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&first, true)));
    assert_eq!(counts(&stub).1, before.1, "the word of the first pick does not ask for the second's picture ({awaiting:?})");
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&second, true)));
    assert_eq!(counts(&stub).1, before.1 + 1, "its own word does ({awaiting:?})");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(2))));
    assert_eq!(pictures_in_words(cx, &view), 1, "and its picture is kept ({awaiting:?})");
    assert!(!inline::picking(key), "a click without Shift ends the second pick when its picture is in ({awaiting:?})");
    assert_eq!(annotations(cx, &view), [1, 2], "each pick's element is a chip ({awaiting:?})");
}

#[gpui_kit::test]
fn a_pick_that_is_stopped_and_begun_again_does_not_take_the_word_of_the_one_before(cx: &mut TestAppContext) {
    replaced_pick(cx, Awaiting::Word);
}

#[gpui_kit::test]
fn a_pick_that_is_stopped_and_begun_again_does_not_take_the_picture_of_the_one_before(cx: &mut TestAppContext) {
    replaced_pick(cx, Awaiting::Picture);
}

fn card_grown_while_waiting(cx: &mut TestAppContext, awaiting: Awaiting) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = waiting(cx, handle, &stub, key, id, awaiting);
    let before = counts(&stub);
    let page = format!("chat-visual-page-{id}");
    let was = frame(cx, handle, &view)[&page].3;
    // The page says that it is taller: its card grows, and its view is put again where the card drew its place.
    hear(cx, handle, &stub, key, Said::Beat { height: 320.0, refused: 0, last: None });
    frame(cx, handle, &view);
    let now = frame(cx, handle, &view)[&page].3;
    assert!(now > was, "the place is taller: {was} then {now} ({awaiting:?})");
    assert!(inline::picking(key), "a card that is taller still shows its page, and the pick is on ({awaiting:?})");
    assert_eq!(counts(&stub), before, "nothing is asked of the page or given back for it ({awaiting:?})");
    // Mended to the new fact: the picture used to be asked for, and kept, of a page that had grown since the click. A page that is another height than it was when the element was clicked (or when
    // the picture was asked for) was laid out again under the part that is to be taken, so that part is of something else: no picture is asked for, or the one that comes is let go of, and the
    // pick goes on, the fields are given back and the Thread says so (`reflowed` has the rest of it).
    if awaiting == Awaiting::Word {
        hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
        assert_eq!(counts(&stub).1, before.1, "no picture is asked for of a page that was laid out again since the click ({awaiting:?})");
    } else {
        hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    }
    assert_eq!(pictures_in_words(cx, &view), 0, "and none is kept ({awaiting:?})");
    assert_eq!(stub.scripts.borrow().last().map(|(_, source)| source.as_str()), Some(picker::SHOT_UNMASK), "with the fields shown again ({awaiting:?})");
    assert_eq!(notes_of(cx, &view).len(), 1, "the Thread says that there is no picture ({awaiting:?})");
    assert_eq!(annotations(cx, &view), [1], "what was clicked stays a chip ({awaiting:?})");
    assert!(inline::picking(key), "and Shift was held, so the page is still pointed at ({awaiting:?})");
}

#[gpui_kit::test]
fn a_page_that_grows_while_the_fields_are_asked_about_keeps_its_pick_and_gets_no_picture(cx: &mut TestAppContext) {
    card_grown_while_waiting(cx, Awaiting::Word);
}

#[gpui_kit::test]
fn a_page_that_grows_while_its_picture_is_awaited_keeps_its_pick_and_the_picture_is_let_go_of(cx: &mut TestAppContext) {
    card_grown_while_waiting(cx, Awaiting::Picture);
}

#[gpui_kit::test]
fn a_page_that_is_refused_a_navigation_while_the_fields_are_asked_about_goes_on_with_its_pick(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = waiting(cx, handle, &stub, key, id, Awaiting::Word);
    let before = counts(&stub);
    // The page asks to go somewhere, and the view refuses: the line under the page says so, and the pick is not the page's to end.
    hear(cx, handle, &stub, key, Said::Refused(Why::Link));
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    assert_eq!(inline::peek(key).refused(), 1, "the refusal was counted");
    assert!(inline::picking(key), "the pick is on");
    assert_eq!(counts(&stub), before, "and nothing is asked of the page or given back for it");
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1, "the picture is kept");
}

#[gpui_kit::test]
fn a_card_that_leaves_the_screen_while_the_picture_is_awaited_ends_the_pick_and_the_picture_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    a_whole_pick(cx, handle, &stub, key, id, 1);
    let nonce = waiting(cx, handle, &stub, key, id, Awaiting::Picture);
    let (sent, asked) = counts(&stub);
    // The card shows its source while the picture is awaited: its page is not on the screen, and the pick is over.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, true, cx))).unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    assert!(!inline::picking(key), "no page, no pick");
    assert_eq!(told_since(&stub, sent), [picker::SHOT_UNMASK, picker::STOP], "what was hidden is given back, and the page is told to stop");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(2))));
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(counts(&stub), (sent + 2, asked), "a picture and a word that come after ask for nothing");
    assert_eq!(pictures_in_words(cx, &view), 1, "no picture of a page that is gone is kept; the one before stays");
    assert_eq!(annotations(cx, &view).len(), 2, "what was clicked stays a chip");
}

#[gpui_kit::test]
fn a_card_that_comes_back_after_it_left_during_a_pick_takes_a_new_pick_with_the_first_picture_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    a_whole_pick(cx, handle, &stub, key, id, 1);
    waiting(cx, handle, &stub, key, id, Awaiting::Picture);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, true, cx))).unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    assert!(!inline::picking(key), "no page, no pick");
    // The page is shown again, and its fields were given back when the pick ended: a new pick goes through.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, false, cx))).unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    a_whole_pick(cx, handle, &stub, key, id, 3);
    assert_eq!(pictures_in_words(cx, &view), 2, "the new pick's picture stands with the first");
    assert_eq!(annotations(cx, &view).len(), 3, "and each pick's element is a chip");
}

#[gpui_kit::test]
fn a_window_that_is_resized_while_the_picture_is_awaited_keeps_the_pick_and_the_picture(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    waiting(cx, handle, &stub, key, id, Awaiting::Picture);
    let before = counts(&stub);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(700.0), px(1200.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    assert!(inline::picking(key), "a window that is resized still shows the page, and the pick is on");
    assert_eq!(counts(&stub), before, "nothing is asked of the page or given back for it");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1, "the picture is kept");
}

#[gpui_kit::test]
fn no_picture_is_asked_for_without_the_pages_yes_for_this_pick_and_the_fields_stay_hidden_until_it_came(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = waiting(cx, handle, &stub, key, id, Awaiting::Word);
    let before = counts(&stub);
    // Words that are no yes: one that is not a truth, one with no yes in it, the yes of another pick and of none, a click, and what is not a message.
    let no_yes = [
        json!({"k": "masked", "nonce": nonce, "ok": "true"}).to_string(),
        json!({"k": "masked", "nonce": nonce, "ok": 1}).to_string(),
        json!({"k": "masked", "nonce": nonce, "ok": null}).to_string(),
        json!({"k": "masked", "nonce": nonce}).to_string(),
        json!({"k": "masked", "nonce": "cv-0000", "ok": true}).to_string(),
        json!({"k": "masked", "ok": true}).to_string(),
        click_message(&nonce, true),
        "not json".to_string(),
        "{}".to_string(),
    ];
    for word in no_yes {
        hear(cx, handle, &stub, key, Said::Picked(word.clone()));
        assert_eq!(counts(&stub), before, "no picture is asked for, and nothing is run in the page, by {word}");
    }
    // A picture that comes before the page said yes is none of this pick's, whether the view made one or not.
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    hear(cx, handle, &stub, key, Said::Shot(None));
    assert_eq!(counts(&stub), before);
    assert_eq!(pictures_in_words(cx, &view), 0);
    assert!(inline::picking(key), "the pick still waits for the page's word");
    assert_eq!(annotations(cx, &view), [1], "and what was clicked is one chip, whatever came");
    // The yes of this pick asks for the picture while the fields are still hidden: nothing was given back in between, and nothing is until the picture came.
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(counts(&stub), (before.0, before.1 + 1));
    let (mask, verdict) = last_two(&stub);
    assert_eq!(mask, picker::SHOT_MASK, "the fields are hidden when the picture is asked for");
    assert!(verdict.contains("__cursioShotMask") && verdict.contains(&nonce), "and it was asked of the page, for this pick, whether it did: {verdict}");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(stub.scripts.borrow().last().map(|(_, source)| source.as_str()), Some(picker::SHOT_UNMASK), "they are shown again when the picture came");
    assert_eq!(pictures_in_words(cx, &view), 1);
}
