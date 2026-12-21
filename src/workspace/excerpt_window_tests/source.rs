//! A quote pressed or taken again after what is kept of its source has changed, in a window of GPUI's test platform: a quote whose record is gone says that its source is unavailable and not that it was
//! taken from no command, and the same lines selected and quoted again with a run to go back to clear the mark that a press left on that chip (`excerpt::mark_lost`) and on no other, while a selection that
//! lay in no run keeps its words as a chip and clears none. The panes are stand-ins (nothing is spawned): the shell is told what a shell with its marks says, as in `excerpt_window_tests.rs`.

use super::*;

#[gpui_kit::test]
fn a_press_on_a_quote_whose_record_is_gone_says_that_its_source_is_unavailable_and_the_same_lines_quoted_again_go_back_to_the_lines(cx: &mut TestAppContext) {
    let scene = stage(cx, 450);
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    let chip = scene.chips(cx).remove(0);
    // The system tidied the temporary folder where the record of the quote was kept: the words stay, and nothing is known of where they came from.
    crate::testkit::small::lose_record(&chip);
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.note(scene.thread, cx).as_deref(), Some(tr!(excerpt::SOURCE_UNAVAILABLE)), "the Thread says that the source is unavailable, and not that there was no command");
    assert_eq!(scene.focused(cx), scene.thread, "nothing is shown in the Terminal");
    assert!(!excerpt::is_lost(&chip), "nothing is known of its lines, so they are not said to be gone");
    assert_eq!(std::fs::read_to_string(&chip).unwrap(), "2\n", "the words are the quote's whatever is kept of where they came from");
    assert_eq!(scene.chips(cx), [chip.clone()]);
    // The person selects the same lines again and quotes them: the same chip, with its record written again, and a press goes to the lines.
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    assert_eq!(scene.chips(cx), [chip.clone()], "it is the chip that it was");
    scene.go_to_the_thread(cx);
    scene.press(&chip, cx);
    assert_eq!(scene.focused(cx), scene.shell, "the Terminal is brought in front");
    assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("2"), "with the quoted lines selected");
}

#[gpui_kit::test]
fn the_same_lines_selected_and_quoted_again_clear_the_mark_of_their_chip_and_no_other_and_a_selection_in_no_run_clears_none(cx: &mut TestAppContext) {
    let scene = stage(cx, 460);
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    scene.select_line(ECHO, 0, 8, cx);
    assert!(scene.quote(scene.shell, cx));
    let chips = scene.chips(cx);
    assert_eq!(chips.len(), 2);
    assert!(!excerpt::is_lost(&chips[0]) && !excerpt::is_lost(&chips[1]), "a fresh quote is not said to be gone");
    // Presses found the lines of both gone while their Terminal was out of sight.
    for chip in &chips {
        excerpt::mark_lost(chip);
    }
    // The first is selected again, where its lines are, and quoted: it is the same chip, and its mark is gone and the other's is not.
    scene.select_line(SEQ, 1, 1, cx);
    assert!(scene.quote(scene.shell, cx));
    assert_eq!(scene.chips(cx), chips);
    assert!(!excerpt::is_lost(&chips[0]), "its lines were selected in the Terminal just now");
    assert!(excerpt::is_lost(&chips[1]), "the quote of another run is left as the press left it");
    // The chip that is not said to be gone goes to its lines when it is pressed.
    scene.go_to_the_thread(cx);
    scene.press(&chips[0], cx);
    assert_eq!(scene.focused(cx), scene.shell, "the Terminal is brought in front");
    assert_eq!(scene.words_selected_in_the_shell(cx).map(|words| words.trim_end().to_string()).as_deref(), Some("2"));
    // A selection that ran over two runs lay in no run of a command: its words are kept as a chip of their own, and no chip loses or gains a mark by it.
    excerpt::mark_lost(&chips[0]);
    let (seq_rows, echo_rows) = (scene.output(SEQ, cx), scene.output(ECHO, cx));
    scene.select((seq_rows.0, 0), (echo_rows.0, 7), cx);
    assert!(scene.quote(scene.shell, cx));
    let all = scene.chips(cx);
    assert_eq!(all.len(), 3, "the words are kept as a chip: {all:?}");
    assert_eq!(&all[..2], &chips[..]);
    assert_eq!(excerpt::record_of(&all[2]).map(|record| record.run), Some(None), "it lay in no run");
    assert!(excerpt::is_lost(&chips[0]) && excerpt::is_lost(&chips[1]) && !excerpt::is_lost(&all[2]));
    // A press on it says what its record says, which is so: it was taken from no one command.
    scene.go_to_the_thread(cx);
    scene.press(&all[2], cx);
    assert_eq!(scene.note(scene.thread, cx).as_deref(), Some(tr!(excerpt::NOT_ONE_COMMAND)));
    assert!(!excerpt::is_lost(&all[2]), "it never had lines to be found gone");
    for chip in &all {
        excerpt::clear_lost(chip);
    }
}
