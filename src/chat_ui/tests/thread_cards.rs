//! The one card of the Thread (`build315_thread_cards_one_style`, his A914a and A914b): how the numbers of `thread_card` hang together, so that none of them can move
//! alone and no card can keep a number of its own. Pure: the boxes are read from what they were told, no window. What a window draws of the cards (the changes card with
//! its four rows and `Show 8 more`, the queue, the questions) is in `window_tests/thread_cards_*.rs`, which read these consts and do not paste their numbers. The two tests
//! that held the line of a card and the words of a card against the numbers of a row of a tool were pins of look and are gone.

use crate::chat_ui::thread_card::{self as card, Seat};
use crate::chat_ui::{S1, S2, S3, code_blocks, user_box};
use crate::design::{self, frame_check::{assert_corner, assert_room, themes, told}};
use crate::theme::contrast;

/// A row stands `SIDE` in from the wash that shows where the pointer is, and the wash stands `ROOM` in from the frame: the first mark and the last word are `S3` from the edge of
/// the card, which is where the quiet word of a card (a button of `SIDE` of room) puts its own words, so the head's `Review`, the rows' figures and the foot's `Undo all` end
/// at one place. The ladder's rungs are the room between: nothing is a number of its own.
#[test]
fn the_edge_of_a_row_is_twelve_in_from_the_edge_of_the_card() {
    assert_eq!(card::ROOM + card::SIDE, S3);
    assert_eq!((card::ROOM, card::SIDE, card::GAP, card::CLOSE), (S1, S2, S2, S1));
    let mut quiet = card::action(("quiet-probe", 0), "quiet-probe", "Review", gpui_kit::hsla(0.0, 0.0, 0.5, 1.0));
    let style = told(&mut quiet);
    assert_eq!([style.padding.left, style.padding.right], [crate::design::frame_check::room(card::SIDE); 2], "a quiet word has `SIDE` of room inside its box");
}

/// The two seats are two frames of one family: a rung of the ladder for the corner, the card's own fill, one edge of the table (a ring inside the box, no border, no shadow of its own), `ROOM` all round.
#[test]
fn the_two_seats_are_two_frames_of_one_family_in_every_scheme() {
    for (name, theme) in themes() {
        for (seat, ground, edge) in [
            (Seat::Thread, code_blocks::card_ground(theme), user_box::edge(&theme)),
            // Mended to the new fact (the owner's A1395): the card over the field has the one fill and hairline of the blocks round the field (`design::block_fill`, `block_edge`), which is the
            // field's own pocket in every look but the Glass, where it is the panel and lets the desktop through.
            (Seat::Field, design::block_fill(&theme), design::block_edge(&theme)),
        ] {
            let what = format!("{name}, {seat:?}");
            let style = told(&mut seat.frame(theme));
            assert_corner(&style, seat.corner(), &what);
            assert_room(&style, (card::ROOM, card::ROOM, card::ROOM, card::ROOM), &what);
            assert_eq!(style.background, Some(gpui_kit::Fill::from(ground)), "{what}: the card's own fill");
            assert_eq!(style.box_shadow, Some(vec![design::edge_ring(edge)]), "{what}: the one ring and no shadow of the card's own");
            let border = &style.border_widths;
            assert!(border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(), "{what}: no border, which would take a point of the room");
            assert_eq!((seat.ground(theme), seat.edge(theme)), (ground, edge), "{what}: the seat says what its frame is made of");
        }
    }
}

/// The card at the end of an answer (`Seat::Turn`) is a frame of the same family: a rung of the ladder for its corner, its own solid fill, the table's one edge (a ring inside the box, no border,
/// no shadow of its own). Its room is Cursor's (`Measures`) and is no part of the family.
#[test]
fn the_card_at_the_end_of_an_answer_is_a_frame_of_the_same_family_in_every_scheme() {
    assert_eq!(Seat::Turn.corner(), design::Form::Card.corner().points(), "a card's corner among the rows");
    for (name, theme) in themes() {
        let what = format!("{name}, {:?}", Seat::Turn);
        let style = told(&mut Seat::Turn.frame(theme));
        assert_corner(&style, Seat::Turn.corner(), &what);
        assert_eq!(style.background, Some(gpui_kit::Fill::from(Seat::Turn.ground(theme))), "{what}: the card's own fill, solid");
        assert_eq!(style.box_shadow, Some(vec![design::edge_ring(Seat::Turn.edge(theme))]), "{what}: the one ring and no shadow of the card's own");
        let border = &style.border_widths;
        assert!(border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(), "{what}: no border, which would take a point of the room");
        assert_eq!(Seat::Turn.edge(theme), theme.outline_of(Seat::Turn.ground(theme)), "{what}: the outline of the Thread, read on the card's own ground, in a Light look too");
    }
}

/// The figures are words: the green of what was added and the red of what was taken away, fitted to the ground of the card they stand on until they read 4.5 to 1, in every scheme and
/// on every seat (the card at the end of an answer has its own ground), and never the tokens of the dots (`waiting` and `done`).
#[test]
fn the_figures_of_a_card_are_words_that_read_on_its_ground_in_every_scheme() {
    for (name, theme) in themes() {
        for seat in [Seat::Thread, Seat::Field, Seat::Turn] {
            let ground = seat.ground(theme);
            for words in ["+26", "-3"] {
                let ink = card::figure_ink(words, seat, theme);
                assert!(contrast(ink, ground) >= code_blocks::READABLE, "{name}, {seat:?}: `{words}` reads {} to 1 on the card", contrast(ink, ground));
                // DELETED (rule 8, a pin of look, b4868): `ink == legible_on(theme.ok or danger, ground)`. The figures of the Thread are Cursor's green and red (`--cursor-added`, `--cursor-removed`)
                // where the person has chosen no colours of a change, and what is held is that whatever they are, they are words that read.
                assert_ne!(ink, theme.done, "{name}: the dot's `done` is no ink of a word");
                assert_ne!(ink, theme.waiting, "{name}: the dot's `waiting` is no ink of a word");
            }
        }
    }
}

/// A folder before the name of a file: short, it is whole; long, its end stays (what tells two files of one name apart is the last folders) from a part of the path on, with an
/// ellipsis before it, and a cluster of letters is never cut: a family of emoji, a flag and a letter with its accents stay whole.
#[test]
fn a_folder_is_cut_from_its_left_at_a_part_of_the_path_and_never_in_a_cluster() {
    use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation as _};
    assert_eq!(card::folder_cut("src/chat_ui/", card::FOLDER_MOST), "src/chat_ui/", "a short folder is whole");
    assert_eq!(card::folder_cut("", 10), "");
    assert_eq!(card::folder_cut("src/chat_ui/window_tests/", 14), "\u{2026}/window_tests/", "the cut fell in `chat_ui`: that part is let go");
    assert_eq!(card::folder_cut("src/chat_ui/window_tests/", 15), "\u{2026}/window_tests/", "the cut at the slash that begins a part");
    assert_eq!(card::folder_cut("a_very_long_single_folder_name/", 12), "\u{2026}/folder_name/", "one part that is longer than the room keeps its end");
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let flags = "\u{1f1f7}\u{1f1fa}\u{1f1e9}\u{1f1ea}";
    let accents = "e\u{301}e\u{301}e\u{301}e\u{301}";
    for folder in [format!("one/{family}{family}{family}/two/"), format!("{flags}{flags}{flags}{flags}/x/"), format!("{accents}{accents}/{accents}/y/"), format!("docs/{family}/{flags}/{accents}/z/")] {
        for most in 1..=folder.chars().count() {
            let cut = card::folder_cut(&folder, most);
            let rest = cut.strip_prefix("\u{2026}/").map_or(cut.as_str(), |rest| rest);
            if cut == folder {
                continue;
            }
            assert!(folder.ends_with(rest), "{cut:?} is the end of {folder:?} (most {most})");
            let at = folder.len() - rest.len();
            assert!(GraphemeCursor::new(at, folder.len(), true).is_boundary(&folder, 0).unwrap(), "{cut:?}: the cut at byte {at} of {folder:?} is inside a cluster (most {most})");
            assert_eq!(rest.graphemes(true).collect::<String>(), rest);
        }
    }
}

/// A Windows parts the names of a folder with `\`, and the cut falls at one of those as it does at a `/`. A Unix reads a `\` as a letter of a name, so the same words are one
/// long part there, and what is cut from them is cut inside it. (Mended with b2922: the mark after the ellipsis was a `/` in front of backslashes, and these lines pinned it; it is the
/// `\` of the folder's own text now, as `the_mark_of_a_cut_folder_is_the_separator_that_its_own_text_uses` says on every system.)
#[test]
#[cfg(windows)]
fn a_folder_of_windows_is_cut_at_a_part_of_the_path_as_one_with_slashes_is() {
    assert_eq!(card::folder_cut(r"src\chat_ui\", card::FOLDER_MOST), r"src\chat_ui\", "a short folder is whole");
    assert_eq!(card::folder_cut(r"src\chat_ui\window_tests\", 14), "\u{2026}\\window_tests\\", "the cut at the slash that begins a part: the slash is not left in front of it");
    assert_eq!(card::folder_cut(r"src\chat_ui\window_tests\", 15), "\u{2026}\\window_tests\\", "the cut fell in `chat_ui`: that part is let go");
    assert_eq!(card::folder_cut(r"C:\Users\someone\project\src\generated\", 20), "\u{2026}\\src\\generated\\", "the cut fell in `project`: the half of that name is let go");
    assert_eq!(card::folder_cut(r"a_very_long_single_folder_name\", 12), "\u{2026}\\folder_name\\", "one part that is longer than the room keeps its end");
}

/// The mark that stands for what was cut is a separator of the folder's own text (b2922): a path that parts its names with `\` has `\` after the ellipsis, and no slash stands in front of backslashes, on
/// every system (the folder of a Thread on a Computer is the text of another system); a path of slashes keeps the slash, and so does one that a Windows shell writes with slashes.
#[test]
fn the_mark_of_a_cut_folder_is_the_separator_that_its_own_text_uses() {
    let windows = r"C:\Users\someone\project\src\generated\";
    let cut = card::folder_cut(windows, 20);
    assert!(cut.starts_with("\u{2026}\\"), "{cut:?}: a Windows path is cut with a backslash after the mark");
    assert!(!cut.contains('/'), "{cut:?}: and no slash stands in front of backslashes");
    let unix = "/Users/someone/project/src/generated/";
    let cut = card::folder_cut(unix, 20);
    assert!(cut.starts_with("\u{2026}/") && !cut.contains('\\'), "{cut:?}: a Unix path keeps the slash");
    let shell = "C:/Users/someone/project/src/generated/";
    let cut = card::folder_cut(shell, 20);
    assert!(cut.starts_with("\u{2026}/") && !cut.contains('\\'), "{cut:?}: a path of slashes that a Windows shell wrote keeps the slash");
    assert_eq!(card::folder_cut(windows, 200), windows, "a folder that fits is whole, with the separators it had");
}

/// The card has no number of its own: a size, a room or a corner that its file says is a name of the table and not a figure, so that one number cannot move without the
/// rest (the lints of the look read the drawing; this reads the source that draws).
#[test]
fn the_file_of_the_card_has_no_number_of_its_own_in_a_measure() {
    let source = crate::testkit::tree::read("src/chat_ui/thread_card.rs");
    for (n, line) in source.lines().enumerate().filter(|(_, line)| !line.trim_start().starts_with("//")) {
        assert!(!line.contains(".border_1()") && !line.contains(".shadow(") && !line.contains(".accent"), "line {}: a card has the one edge and no accent: {line}", n + 1);
        let code = line.split("//").next().unwrap_or("");
        for at in code.match_indices("px(").map(|(at, _)| at + 3) {
            let next = code[at..].chars().next().unwrap_or(' ');
            assert!(!next.is_ascii_digit(), "line {}: a measure is a name of the table, not a figure: {line}", n + 1);
        }
        for call in ["rounded(", "text_size(", "line_height(", ".gap(", ".w(", ".h(", ".p(", ".px(", ".py("] {
            for (at, _) in code.match_indices(call) {
                let inside = &code[at + call.len()..];
                assert!(!inside.starts_with(|c: char| c.is_ascii_digit()), "line {}: `{call}` takes a figure: {line}", n + 1);
            }
        }
    }
}
