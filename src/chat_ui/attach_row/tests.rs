//! The rules under the row of files (`attach_row`): which files stand in it for a room, what the chip counts, what the lines of the list call the files. The drawing of the row, the chip
//! and the list in a window is `window_tests/attach_row.rs`.

use super::*;
use media_row::{GAP, THUMB};

const CARD: f32 = 176.0;

/// The most files that stand in a row `room` wide, found the slow way: the first `n` and the chip of the rest, side by side, fit.
fn slow_shown(widths: &[f32], room: f32) -> usize {
    let total = widths.len();
    let width_of = |n: usize| -> f32 {
        let files = widths[..n].iter().sum::<f32>() + GAP * n.saturating_sub(1) as f32;
        if n == total { files } else { files + if n > 0 { GAP } else { 0.0 } + more_width(total - n) }
    };
    (1..=total).rev().find(|&n| width_of(n) + SAFETY <= room).unwrap_or(1)
}

#[test]
fn files_that_fit_all_stand_and_the_chip_is_not_there() {
    let all = plan(&[THUMB; 5], 5.0 * THUMB + 4.0 * GAP + SAFETY);
    assert_eq!(all, Plan { shown: 5, hidden: 0, squeeze: None });
    let none = plan(&[], 300.0);
    assert_eq!(none, Plan { shown: 0, hidden: 0, squeeze: None });
}

#[test]
fn what_does_not_fit_is_counted_exactly_and_shown_plus_hidden_is_every_file() {
    // Twenty pictures in a row of 700: each takes 48 with its gap, and the chip takes 72 and a gap.
    let widths = [THUMB; 20];
    let said = plan(&widths, 700.0);
    assert_eq!(said.shown + said.hidden, 20);
    assert_eq!(said.shown, slow_shown(&widths, 700.0));
    assert!(said.hidden > 0 && said.squeeze.is_none());
    // The chip that is said is the count of the files that are not in the row, whatever the count is.
    for room in [220.0, 330.0, 420.0, 520.0, 700.0] {
        let said = plan(&widths, room);
        assert_eq!(said.shown + said.hidden, 20, "at {room}");
        assert_eq!(more_words(said.hidden), format!("More {}", said.hidden));
    }
}

#[test]
fn a_wider_row_never_holds_fewer_files_than_a_narrower_one_and_always_holds_the_first() {
    let mixed = [THUMB, THUMB, CARD + CARD_HANG, THUMB, CARD + CARD_HANG, CARD + CARD_HANG, THUMB, THUMB, THUMB, CARD + CARD_HANG];
    let hundred = vec![THUMB; 120];
    for widths in [&mixed[..], &hundred[..]] {
        let mut least = 0;
        for room in (60..2000).step_by(3) {
            let now = plan(widths, room as f32);
            assert!(now.shown >= 1, "the first file stands at {room}");
            assert!(now.shown >= least, "at {room} the row held {} where a narrower one held {least}", now.shown);
            assert_eq!(now.shown + now.hidden, widths.len());
            least = now.shown;
            // What stands, with the chip after it, is in the room, where the first file and the chip stand in it at all.
            let first_fits = widths[0] + GAP + more_width(widths.len() - 1) + SAFETY <= room as f32;
            if now.hidden > 0 && now.squeeze.is_none() && first_fits {
                let used = row_width(&widths[..now.shown]) + GAP + more_width(now.hidden);
                assert!(used <= room as f32, "{used} stands in {room}");
            }
        }
    }
}

#[test]
fn the_plan_is_what_the_slow_way_says_at_every_room_for_a_mix_of_pictures_and_cards() {
    let widths: Vec<f32> = (0..14).map(|n| if n % 3 == 1 { CARD + CARD_HANG } else { THUMB }).collect();
    for room in (200..1600).step_by(7) {
        let room = room as f32;
        let now = plan(&widths, room);
        if now.squeeze.is_none() {
            assert_eq!(now.shown, if row_width(&widths) + SAFETY <= room { widths.len() } else { slow_shown(&widths, room) }, "at {room}");
        }
    }
}

#[test]
fn a_pane_narrower_than_one_card_and_the_chip_squeezes_the_card_and_keeps_the_chip() {
    let widths = [CARD + CARD_HANG; 4];
    let narrow = plan(&widths, 220.0);
    assert_eq!((narrow.shown, narrow.hidden), (1, 3));
    let squeezed = narrow.squeeze.expect("the card is squeezed");
    assert!(squeezed >= SQUEEZE_LEAST && squeezed + GAP + more_width(3) <= 220.0 + 0.01, "{squeezed}");
    // A room that holds the card and the chip squeezes nothing.
    assert_eq!(plan(&widths, 400.0).squeeze, None);
    // A room that is not a number is a room of nothing: the first file stands, and the plan does not fall over.
    for odd in [f32::NAN, -5.0, 0.0] {
        let said = plan(&widths, odd);
        assert_eq!((said.shown, said.hidden), (1, 3));
    }
}

#[test]
fn the_chip_is_wider_by_a_figure_for_each_past_the_second() {
    assert_eq!(more_width(1), MORE_LEAST);
    assert_eq!(more_width(99), MORE_LEAST);
    assert_eq!(more_width(100), MORE_LEAST + MORE_FIGURE);
    assert_eq!(more_width(12_345), MORE_LEAST + 3.0 * MORE_FIGURE);
    // A file is wider than the figure that the chip gains for a count with one more, so that one more file never makes room.
    assert!(THUMB + GAP > MORE_FIGURE);
}

#[test]
fn a_card_is_eleven_rems_and_the_x_of_one_that_can_be_taken_off_hangs_past_it() {
    assert_eq!(card_width(false), 176.0);
    assert_eq!(card_width(true), 176.0 + CARD_HANG);
    assert_eq!(widths(&[media_row::Shape::Thumb, media_row::Shape::Card], true), vec![THUMB, 176.0 + CARD_HANG]);
}

#[test]
fn the_first_frame_guesses_the_room_from_the_column_and_a_measure_replaces_it() {
    assert_eq!(guess_of(Kind::SentCards, 780.0), 780.0);
    assert_eq!(guess_of(Kind::SentPictures, 780.0), 780.0 - 2.0 * user_box::TEXT_IN);
    assert_eq!(guess_of(Kind::Edit, 780.0), guess_of(Kind::SentPictures, 780.0));
    assert_eq!(guess_of(Kind::Draft, 780.0), 780.0 - 2.0 * field::SIDE - DRAFT_RIGHT);
    let kept = Kept::default();
    assert!(kept.note_room(Kind::Draft, 600.0), "a first measure is news");
    assert!(!kept.note_room(Kind::Draft, 600.2), "a width that is the same to the half point is not");
    assert!(kept.note_room(Kind::Draft, 480.0));
    assert_eq!(kept.room(Kind::Draft), Some(480.0));
    assert!(!kept.note_room(Kind::Draft, f32::NAN) && !kept.note_room(Kind::Draft, 0.0), "no width that is no width is noted");
    assert_eq!(kept.room(Kind::SentCards), None, "each kind of row has its own room");
}

fn said(paths: &[&str]) -> Vec<(String, Option<String>)> {
    let called = vec![None; paths.len()];
    labels(paths, &called).into_iter().map(|label| (label.name, label.folder)).collect()
}

#[test]
fn a_name_that_is_its_own_has_no_folder_and_two_of_one_name_are_told_apart_by_the_least_of_their_folders() {
    assert_eq!(said(&["/p/a/one.png", "/p/b/two.png"]), [("one.png".to_string(), None), ("two.png".to_string(), None)]);
    let twins = said(&["/p/docs/chat.rs", "/p/src/chat.rs", "/p/src/other.rs"]);
    assert_eq!(twins[0], ("chat.rs".to_string(), Some("docs".to_string())));
    assert_eq!(twins[1], ("chat.rs".to_string(), Some("src".to_string())));
    assert_eq!(twins[2], ("other.rs".to_string(), None));
    // The same file twice has the same tail whole, so each says its last folders, and the list still shows both.
    let same = said(&["/p/a/b/shot.png", "/p/a/b/shot.png"]);
    assert_eq!(same[0].1.as_deref(), Some("a/b"));
    assert_eq!(same[1].1.as_deref(), Some("a/b"));
}

#[test]
fn a_file_the_window_named_keeps_its_name_and_says_no_folder_and_a_long_unicode_name_is_whole_here() {
    let called = vec![Some("Pasted image".to_string()), Some("Pasted image 2".to_string())];
    let told = labels(&["/tmp/x/1.png", "/tmp/x/2.png"], &called);
    assert_eq!((told[0].name.as_str(), told[0].folder.as_deref()), ("Pasted image", None));
    assert_eq!((told[1].name.as_str(), told[1].folder.as_deref()), ("Pasted image 2", None));
    // The cut of a long name is the drawing's (`facts::cut_middle`, by clusters); the label keeps the name as it is.
    let long = format!("/p/{}.txt", "отчёт-о-проверке-👩‍👩‍👧‍👦-".repeat(8));
    let told = labels(&[long.as_str()], &[None]);
    assert!(told[0].name.starts_with("отчёт-о-проверке-") && told[0].name.ends_with(".txt"));
    let cut = crate::facts::cut_middle(&told[0].name, NAME_MOST);
    assert!(cut.chars().count() <= NAME_MOST && cut.ends_with(".txt") && cut.contains('\u{2026}'), "{cut}");
}

#[test]
fn the_names_of_a_row_and_its_list_are_the_ones_a_script_knows() {
    let strip = |kind, ix| Strip { kind, ix };
    assert_eq!(Strip::draft().chip_name(), "chat-file-more");
    assert_eq!(strip(Kind::SentPictures, 4).chip_name(), "user-file-more-4");
    assert_eq!(strip(Kind::SentCards, 4).chip_name(), "user-card-more-4");
    assert_eq!(strip(Kind::Edit, 4).chip_name(), "msg-edit-file-more-4");
    assert_eq!(Strip::draft().list_prefix(), "chat-file-list");
    // The two rows of a message that was sent open the one list of the message.
    assert_eq!(strip(Kind::SentPictures, 4).list_prefix(), strip(Kind::SentCards, 4).list_prefix());
    assert!(Kind::Draft.changes() && Kind::Edit.changes() && !Kind::SentPictures.changes() && !Kind::SentCards.changes());
}

#[test]
fn a_chip_is_there_for_the_list_only_while_the_last_frame_painted_it_and_only_for_its_own_row() {
    let kept = Kept::default();
    let (draft, sent) = (Strip::draft(), Strip { kind: Kind::SentPictures, ix: 2 });
    assert!(!kept.chip_drawn(draft) && !kept.chip_drawn(sent), "no frame has painted a chip yet");
    // A chip says so as it paints, and the other row's chip is not it.
    kept.begin_frame();
    kept.note_chip(draft, Bounds::default());
    assert!(kept.chip_drawn(draft) && !kept.chip_drawn(sent));
    // The next frame draws both rows with a chip.
    kept.begin_frame();
    kept.note_chip(sent, Bounds::default());
    kept.note_chip(draft, Bounds::default());
    assert!(kept.chip_drawn(draft) && kept.chip_drawn(sent));
    // The frame after that is of a pane with room for every file of the field: no chip of the field, though one stood a frame ago. The chip of the message is still there.
    kept.begin_frame();
    kept.note_chip(sent, Bounds::default());
    assert!(!kept.chip_drawn(draft), "a frame that did not paint the chip does not have it");
    assert!(kept.chip_drawn(sent));
}

#[test]
fn a_stop_that_a_row_can_stop_drawing_says_which_row_it_is_in_and_the_stops_of_the_list_say_none() {
    let strip = |kind, ix| Some(Strip { kind, ix });
    // The chip and the buttons of a thumbnail, in each row.
    assert_eq!(Strip::of_stop("chat-file-more"), strip(Kind::Draft, 0));
    assert_eq!(Strip::of_stop("chat-file-0-remove"), strip(Kind::Draft, 0));
    assert_eq!(Strip::of_stop("chat-file-12-mark"), strip(Kind::Draft, 0));
    assert_eq!(Strip::of_stop("user-file-more-3"), strip(Kind::SentPictures, 3));
    assert_eq!(Strip::of_stop("user-card-more-3"), strip(Kind::SentCards, 3));
    assert_eq!(Strip::of_stop("msg-edit-file-more-5"), strip(Kind::Edit, 5));
    assert_eq!(Strip::of_stop("msg-edit-file-5-2-remove"), strip(Kind::Edit, 5));
    // Every chip is known by the name that it is called, and the names agree.
    for each in [Strip::draft(), Strip { kind: Kind::SentPictures, ix: 7 }, Strip { kind: Kind::SentCards, ix: 7 }, Strip { kind: Kind::Edit, ix: 7 }] {
        assert_eq!(Strip::of_stop(&each.chip_name()), Some(each), "{}", each.chip_name());
    }
    // What the list draws, what only a script names, the files themselves and the stops of other places are no stop of a row.
    for name in [
        "chat-file-list-2",
        "chat-file-list-2-remove",
        "chat-file-list-2-mark",
        "chat-file-row",
        "chat-file-3",
        "chat-file-x-remove",
        "chat-file-3-drop",
        "user-file-more-x",
        "user-file-list-3-1",
        "msg-edit-file-row-5",
        "msg-edit-file-5-2",
        "msg-edit-file-5-2-mark",
        "msg-edit-file-list-5-1",
        "peek-user-1-login.png-20",
        "chat-picture-4-remove",
        "",
    ] {
        assert_eq!(Strip::of_stop(name), None, "{name:?}");
    }
}
