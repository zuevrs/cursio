//! A comment on an element of a live visual (`inline`). The pill `Comment` on the head of the card points at the page with the pick of the Browser (`browser::native::pick`: a script in the world
//! of the page's view that the page's own scripts can neither see nor answer), and an element that is clicked goes to the Thread's draft as an element picked in the Browser does: a chip,
//! `Annotation N` (`annotation_chip`), and the picture of the element, which stands in the words where the caret is (or in the row of files) with the keyboard in the field for the comment.
//! Nothing is sent: what is written round them is the person's, and so is Return.
//!
//! What is picked is read as the Browser reads it (`annotate::pick`: the value of a field, an address with a key in it and the like are left out of the words). The picture is the part of the
//! page that the element's box covers, made by the page's own view, so it shows what the person sees there and no more: what the page holds and does not draw (a `type=hidden` field, a node
//! that is not shown) is not in it, and a field that holds a secret is hidden for the moment that the picture is made (`picker::SHOT_MASK`, taken away by `picker::SHOT_UNMASK` when it has come).
//! The picture is asked for only after the page has said that it hid them all (`picker::shot_verdict`): a page too big to look through in its budget, or a script that failed, gets no picture, and
//! the element stays a chip that can be commented on without one.
//!
//! The part of the page that is taken is the box that the click found the element in, so it is the element's only where the page is laid out as it was. The page says where the element is NOW
//! when it answers about its fields (`picker::decode_seen`), and the height that the page last told is looked at again when the picture comes. Where either is not what the click found (the box
//! moved or changed its size, the window is another size, the page is another height) no picture is asked for, or the one that came is let go of: it goes the way of a picture that could not be
//! made, so what was hidden is given back, the Thread says so, the element stays a chip with its words, and the pick goes on or ends as it would have. A page that cannot say where the element
//! is is told by its height, and one that is as tall as it was is taken at its word as before. What a page moves inside a window of the same size and height after it has said is not seen.
//!
//! The pick is of THIS page, as it is now. It ends where the card does not show the page any more (scrolled out, another tab, the page replaced or stopped, its view let go of), at the
//! click of a person who does not hold Shift, and at Escape in the page or a second press of the pill, whatever is awaited then. A picture that comes after the pick ended is let go of, and nothing
//! of it is kept.
//!
//! What is awaited (the page's word that it hid its fields, then the picture) has no timer of its own. A page that cannot say is cut by the watch of the page (`inline::tick`: it has said nothing for
//! as long as it may) or by the word that its process ended, and the pick goes with it; a page that is alive and does not say asks for no picture, so the wait leaves nothing in one, only its fields
//! hidden until the person ends the pick.

use super::html::{Event, MOST_PICK};
use super::inline::{self, Key};
use super::*;
use crate::browser::native::pick as picker;
use gpui_kit::{AnyWindowHandle, Hsla};

/// The most that the picture of an element may weigh: what is more is not kept (a picture of a page's part is a few hundred kilobytes; the limit is what a file may be to go along with a message).
const MOST_SHOT: usize = 10 * 1024 * 1024;
/// The least that an element's part of the view may be on a side, in points: less is a line or a dot, and it has no picture worth keeping.
const LEAST_SIDE: f64 = 4.0;
/// The most that a part of the view that is asked for may be on a side, in points: the view of a card is not larger than this, and the number is a page's to make absurd.
const MOST_SIDE: f64 = 4000.0;

/// A word that a page cannot guess: made of the clock and the process, once for each pick.
fn fresh_nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::SystemTime::UNIX_EPOCH).map(|since| since.as_nanos()).unwrap_or(0));
    hasher.write_u32(std::process::id());
    format!("cv-{:016x}", hasher.finish())
}

/// A colour as the style of a page writes it.
fn css(colour: Hsla) -> String {
    let rgb = colour.to_rgb();
    let part = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    // The name of the style's function is an argument: it is no text of the window, and the format string is holes and commas.
    format!("{}({}, {}, {}, {:.2})", "rgba", part(rgb.r), part(rgb.g), part(rgb.b), rgb.a)
}

/// The part of the view that an element covers, as the corner and the size in points, held inside the view (`viewport` is its size): none where nothing of the element is in it, or what is in it is
/// no more than a line.
pub(super) fn part_in_view(x: f64, y: f64, width: f64, height: f64, viewport: (u32, u32)) -> Option<[f64; 4]> {
    if ![x, y, width, height].iter().all(|number| number.is_finite()) {
        return None;
    }
    let (left, top) = (x.max(0.0), y.max(0.0));
    let (right, bottom) = ((x + width).min(f64::from(viewport.0)), (y + height).min(f64::from(viewport.1)));
    let (wide, high) = (right - left, bottom - top);
    (wide >= LEAST_SIDE && high >= LEAST_SIDE).then_some([left, top, wide.min(MOST_SIDE), high.min(MOST_SIDE)])
}

impl ChatView {
    /// The pill `Comment` on the head of a live visual: the page is pointed at, so that the element that is clicked goes to the draft; pressed again while it is on, it stops. Where the Thread
    /// cannot take an element and a picture along, the Thread says why and the page is left alone.
    pub(super) fn comment_on_visual(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let number = window.window_handle().window_id().as_u64();
        if inline::end_pick(number, key) {
            cx.notify();
            return;
        }
        if let Err(why) = self.takes_annotation() {
            self.picture_note(why, cx);
            return;
        }
        if !self.can_comment_on_a_picture(cx) {
            self.picture_note(tr!("This Thread cannot take a picture along with a comment").to_string(), cx);
            return;
        }
        let nonce = fresh_nonce();
        let theme = self.theme;
        let script = picker::start_script(&nonce, &css(theme.pick), &css(theme.pick.opacity(0.14)), &css(theme.on_pick));
        if !inline::begin_pick(number, key, cx.entity().downgrade(), nonce, &script) {
            self.picture_note(tr!("This page is not shown right now, so an element of it cannot be picked").to_string(), cx);
        }
        cx.notify();
    }
}

/// Tells the Thread something in its own words (a line of the Thread that says what did not happen).
fn say(view: &WeakEntity<ChatView>, words: String, cx: &mut App) {
    view.update(cx, |chat, cx| chat.picture_note(words, cx)).ok();
}

/// The window that has this number.
fn window_of(number: u64, cx: &App) -> Option<AnyWindowHandle> {
    cx.windows().into_iter().find(|handle| handle.window_id().as_u64() == number)
}

/// What the pick script of a visual said, or the picture that was asked of its view: read here, after the book was let go of. A message that is not of the pick that is on (its word is not the
/// one that the script was given) is none; so is one that comes when there is no pick.
pub(super) fn heard(window: u64, key: Key, event: Event, cx: &mut App) {
    let Some((nonce, view, shooting, masking)) = inline::with_pick(key, |pick| (pick.nonce.clone(), pick.view.clone(), pick.shooting, pick.masking)) else { return };
    match event {
        Event::Picked(json) => {
            if json.len() > MOST_PICK {
                return;
            }
            // While the page is asked whether it hid its fields, its answer is what is waited for.
            if let Some(part) = masking
                && let Some(hidden) = picker::decode_masked(&json, &nonce)
            {
                masked(window, key, part, hidden, picker::decode_seen(&json, &nonce), &view, cx);
                return;
            }
            match picker::decode(&json, &nonce) {
                // Escape in the page ends the pick whatever is awaited, as a second press of the pill does: the page has stopped pointing by then, and a pick that went on would be lit with nothing to click.
                Some(picker::Said::End) => {
                    inline::end_pick(window, key);
                    redraw(&view, cx);
                }
                // One picture at a time: a click while the page is asked about its fields, or while the first picture is awaited, is let go of, so that one pick is one picture.
                Some(picker::Said::Picked(picked)) if !shooting => picked_element(window, key, &nonce, *picked, &view, cx),
                _ => {}
            }
        }
        // A picture is of the pick that asked for it, and it is asked for after the page said that its fields are hidden: one that comes before that, or when none was asked for, is none of this pick's.
        Event::Shot(png) if shooting && masking.is_none() => shot_came(window, key, png, &view, cx),
        _ => {}
    }
}

fn redraw(view: &WeakEntity<ChatView>, cx: &mut App) {
    view.update(cx, |_, cx| cx.notify()).ok();
}

/// An element was clicked: it is read as the Browser reads one and goes to the draft as a chip, and the picture of the part of the page that it covers is asked for.
fn picked_element(window: u64, key: Key, nonce: &str, picked: picker::Picked, view: &WeakEntity<ChatView>, cx: &mut App) {
    let keep_pointing = picked.shift;
    let (annotation, outline) = match picker::read(&picked, "", "") {
        Ok(read) => read,
        Err(miss) => {
            // The pick goes on: another element may be clicked.
            say(view, miss.words(), cx);
            return;
        }
    };
    let rect = outline.rect.bounded();
    let Some(part) = part_in_view(rect.x, rect.y, rect.width, rect.height, picked.viewport) else {
        say(view, tr!("That element is not in view, so it has no picture to attach").to_string(), cx);
        return;
    };
    let added = view.update(cx, |chat, cx| chat.add_annotation(&annotation, cx));
    match added {
        Ok(Ok(_)) => {}
        Ok(Err(why)) => {
            say(view, why, cx);
            inline::end_pick(window, key);
            redraw(view, cx);
            return;
        }
        Err(_) => {
            inline::end_pick(window, key);
            return;
        }
    }
    // Where the page stood at the click: what it says of the element after, and the height it tells then, are told from this (`masked`, `shot_came`).
    let clicked = picker::Seen::of_click([rect.x, rect.y, rect.width, rect.height], picked.viewport);
    let height = inline::page_height(key);
    inline::with_pick(key, |pick| {
        pick.shooting = true;
        pick.pointing = keep_pointing;
        pick.masking = Some(part);
        pick.clicked = Some(clicked);
        pick.height = height;
    });
    // The fields that could hold a secret are hidden first, and the picture is asked for when the page has said that they are (`masked`): a page that could not say so gets none.
    let asked = inline::script_in(window, key, picker::SHOT_MASK) && inline::script_in(window, key, &picker::shot_verdict(nonce));
    if !asked {
        masked(window, key, part, false, None, view, cx);
        return;
    }
    redraw(view, cx);
}

/// Whether the page is as tall as it said it was (it tells its height in whole points, and the card holds that): a page that has said none, or is not known, gives no reason to say it moved.
fn same_height(then: Option<f32>, now: Option<f32>) -> bool {
    match (then, now) {
        (Some(then), Some(now)) => (then - now).abs() < 0.5,
        _ => true,
    }
}

/// The page said whether it hid what must not be in the picture of the element, and where the element is now (`seen`). Where it did, and the element is where the click found it, the picture is
/// asked for. Where it did not (a page too big to look through in its budget, a step of the script that failed), or the page was laid out again since the click (the box moved, the window or the
/// page's height changed: the part that was to be taken is of something else now), no picture is made: what was hidden is given back, the Thread says so, and the element stays a chip that can
/// be commented on without a picture.
fn masked(window: u64, key: Key, part: [f64; 4], hidden: bool, seen: Option<picker::Seen>, view: &WeakEntity<ChatView>, cx: &mut App) {
    let height = inline::page_height(key);
    let still = inline::with_pick(key, |pick| {
        pick.masking = None;
        let still = match (&pick.clicked, &seen) {
            // The page measured the element again: it is where the click found it, or it is not.
            (Some(then), Some(now)) => then.is_still(now),
            // A page that could not say is told by its height.
            _ => same_height(pick.height, height),
        };
        // From here the picture is what is waited for, and it is of the page as it is now: a height that changes before it comes is a page that moved after.
        pick.height = height;
        still
    })
    .unwrap_or(true);
    if hidden && still && inline::shoot(window, key, part) {
        redraw(view, cx);
        return;
    }
    inline::script_in(window, key, picker::SHOT_UNMASK);
    let pointing = inline::with_pick(key, |pick| {
        pick.shooting = false;
        pick.pointing
    });
    if pointing == Some(false) {
        inline::end_pick(window, key);
    }
    say(view, tr!("The picture of the element could not be made").to_string(), cx);
    redraw(view, cx);
}

/// The picture of the element came (or did not): where the pick is still on it goes into the draft; where the pick ended meanwhile it is let go of.
fn shot_came(window: u64, key: Key, png: Option<Vec<u8>>, view: &WeakEntity<ChatView>, cx: &mut App) {
    // What was hidden for the picture is given back whatever came of it.
    inline::script_in(window, key, picker::SHOT_UNMASK);
    let height = inline::page_height(key);
    let standing = inline::with_pick(key, |pick| {
        pick.shooting = false;
        (pick.pointing, same_height(pick.height, height))
    });
    let Some((pointing, still)) = standing else { return };
    if !pointing {
        inline::end_pick(window, key);
    }
    redraw(view, cx);
    // A page that is another height than it was when the picture was asked for has moved under the part that was taken: those pixels are not the element's, and they are let go of whole, as a
    // picture that could not be made is.
    let bytes = match png.filter(|_| still) {
        Some(bytes) if !bytes.is_empty() && bytes.len() <= MOST_SHOT => bytes,
        Some(_) => {
            say(view, tr!("The picture of the element is too large to attach").to_string(), cx);
            return;
        }
        None => {
            say(view, tr!("The picture of the element could not be made").to_string(), cx);
            return;
        }
    };
    let path = match keep_picture(&Picture { bytes, extension: "png" }, &pasted_dir()) {
        Ok(path) => path,
        Err(error) => {
            say(view, tr_f!("The picture of the element was not kept: {}", crate::io_words::why(&error)), cx);
            return;
        }
    };
    // The window is written to once what asked is over: this may be the window's own update that is going on (a view's word is read in it), and a window is not updated inside itself.
    if let Some(handle) = window_of(window, cx) {
        let view = view.clone();
        cx.defer(move |cx| {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |chat, cx| chat.attach_fragment(&path, window, cx)).ok();
            })
            .ok();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_of_the_view_that_an_element_covers_is_held_inside_the_view_and_a_line_is_no_part() {
        let view = (800, 600);
        assert_eq!(part_in_view(10.0, 20.0, 100.0, 50.0, view), Some([10.0, 20.0, 100.0, 50.0]));
        // An element that goes past an edge is cut at the edge, on each side.
        assert_eq!(part_in_view(-30.0, -10.0, 100.0, 50.0, view), Some([0.0, 0.0, 70.0, 40.0]));
        assert_eq!(part_in_view(750.0, 580.0, 100.0, 50.0, view), Some([750.0, 580.0, 50.0, 20.0]));
        // Nothing of it in the view, a line, a dot and what is no number are no part.
        assert_eq!(part_in_view(900.0, 20.0, 100.0, 50.0, view), None, "right of the view");
        assert_eq!(part_in_view(10.0, 700.0, 100.0, 50.0, view), None, "under the view");
        assert_eq!(part_in_view(10.0, 20.0, 100.0, 2.0, view), None, "two points tall is a line");
        assert_eq!(part_in_view(10.0, 20.0, 0.0, 0.0, view), None);
        assert_eq!(part_in_view(f64::NAN, 20.0, 100.0, 50.0, view), None);
        assert_eq!(part_in_view(10.0, 20.0, f64::INFINITY, 50.0, view), None);
        // A page may say anything of its own size: the part asked for is bounded.
        assert_eq!(part_in_view(0.0, 0.0, 1.0e9, 1.0e9, (20_000, 20_000)), Some([0.0, 0.0, 4000.0, 4000.0]));
    }

    #[test]
    fn a_page_is_as_tall_as_it_said_to_within_half_a_point_and_a_page_that_said_nothing_is_not_taken_to_have_moved() {
        assert!(same_height(Some(200.0), Some(200.0)));
        assert!(same_height(Some(200.0), Some(200.4)), "the page tells whole points, and a card holds what it told");
        assert!(!same_height(Some(200.0), Some(201.0)), "a point is a change that the card makes (`Live::hear`)");
        assert!(!same_height(Some(320.0), Some(200.0)));
        // Nothing to go by is no reason to say that a page moved: a pick that has no height, or a visual that the book does not know, is not refused for it.
        assert!(same_height(None, Some(200.0)) && same_height(Some(200.0), None) && same_height(None, None));
    }

    #[test]
    fn the_scripts_that_hide_and_give_back_name_the_same_place_and_touch_nothing_but_the_style_of_a_field() {
        // The two scripts share the place that the hidden fields are kept in, so that what one hides the other gives back.
        assert!(picker::SHOT_MASK.contains("__cursioShotMask") && picker::SHOT_UNMASK.contains("__cursioShotMask"));
        // What they change is the visibility of a field and nothing else: no value is read, written or sent.
        for script in [picker::SHOT_MASK, picker::SHOT_UNMASK] {
            assert!(!script.contains(".value") && !script.contains("postMessage") && !script.contains("innerHTML"), "{script}");
        }
        // What the pick draws over the page is hidden for the picture too, so that the outline of the element is not in it.
        assert!(picker::SHOT_MASK.contains("__cursioPickState") && picker::SHOT_MASK.contains("P.host"));
        // The kinds of field that are hidden include the ones a person would not want in a picture that goes to an agent.
        for kind in ["password", "one-time-code", "cc-", "token", "otp"] {
            assert!(picker::SHOT_MASK.contains(kind), "{kind} is hidden");
        }
    }

    #[test]
    fn the_script_that_asks_whether_the_fields_were_hidden_reads_the_same_place_and_nothing_of_a_field() {
        let verdict = picker::shot_verdict("cv-1");
        // It asks the place that the mask keeps what it hid in, and says what it says by the call of the system: no value is read and nothing is built from the page's text.
        assert!(verdict.contains("__cursioShotMask"));
        assert!(!verdict.contains(".value") && !verdict.contains("innerHTML") && !verdict.contains("eval("), "{verdict}");
        assert!(verdict.contains("cv-1"), "it carries the word of the pick that asked");
    }

    #[test]
    fn a_pick_word_is_made_afresh_each_time_and_a_colour_is_written_as_a_page_reads_it() {
        assert_ne!(fresh_nonce(), fresh_nonce());
        assert!(fresh_nonce().starts_with("cv-"));
        assert_eq!(css(gpui_kit::hsla(0.0, 0.0, 0.0, 1.0)), "rgba(0, 0, 0, 1.00)");
        assert_eq!(css(gpui_kit::hsla(0.0, 0.0, 1.0, 0.5)), "rgba(255, 255, 255, 0.50)");
    }
}
