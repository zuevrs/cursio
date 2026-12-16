//! Sequences of emoji and letters written with their marks, as the pointer takes them and as the bar over a selection copies them. To the pointer each of them is one thing, and what is copied is whole or is not
//! copied: a family with a member short, a flag of one letter, an `e` that lost its accent, a blank that was trimmed off a mark that stood on it are different words in the place that they are pasted.

use super::*;
use unicode_segmentation::UnicodeSegmentation;

fn pick(text: &str, anchor: usize, cursor: usize) -> HisPick {
    HisPick::new(0, text.to_string().into(), anchor, cursor, false)
}

/// Sequences that the table of clusters (UAX #29) has held as one cluster for years (the emoji of 2016 and the marks before them), each with a name for the message of a failure.
const ONE_LETTER: &[(&str, &str)] = &[
    ("a family", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}"),
    ("a couple with a heart", "\u{1f469}\u{200d}\u{2764}\u{fe0f}\u{200d}\u{1f468}"),
    ("a skin tone", "\u{1f44d}\u{1f3fd}"),
    ("a person with a tone and a job", "\u{1f9d1}\u{1f3fd}\u{200d}\u{1f4bb}"),
    ("a flag of two letters", "\u{1f1f7}\u{1f1fa}"),
    ("a flag of a region, written with tags", "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}"),
    ("a rainbow flag", "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}"),
    ("a key cap", "1\u{fe0f}\u{20e3}"),
    ("a letter with two accents", "a\u{300}\u{301}"),
    ("a letter under a stack of marks", "z\u{335}\u{321}\u{31b}\u{353}"),
    ("a Hangul syllable written in its parts", "\u{1112}\u{1161}\u{11ab}"),
    ("a Hindi letter with its vowel sign", "\u{928}\u{93f}"),
    ("a Thai letter with a vowel and a tone", "\u{e01}\u{e34}\u{e49}"),
    ("an Arabic letter with its vowel marks", "\u{628}\u{64e}\u{651}"),
    ("a Hebrew letter with a point", "\u{5e9}\u{5c1}"),
    ("a return and a line feed", "\r\n"),
];

/// The places round a sequence in the tests: nothing, blanks and words, and letters that touch it.
const AROUND: &[(&str, &str)] = &[("", ""), ("ab ", " cd"), ("\u{e9}", "\u{e9}")];

#[test]
fn each_of_the_sequences_is_one_cluster_of_the_table_that_the_window_reads() {
    for (name, sequence) in ONE_LETTER {
        assert_eq!(sequence.graphemes(true).count(), 1, "{name}: if the table moves, the sequences of these tests say so here and not in every test after it");
    }
}

#[test]
fn two_places_inside_a_sequence_take_all_of_it_and_never_a_part() {
    for (name, sequence) in ONE_LETTER {
        for (before, after) in AROUND {
            let text = format!("{before}{sequence}{after}");
            let at = before.len();
            for from in 0..=sequence.len() {
                for to in 0..=sequence.len() {
                    if from == to {
                        continue;
                    }
                    let held = pick(&text, at + from, at + to);
                    assert_eq!(held.words(), *sequence, "{name} between {before:?} and {after:?}: the places {from} and {to} of it");
                }
            }
        }
    }
}

#[test]
fn a_drag_that_ends_inside_a_sequence_takes_it_whole_whichever_side_it_came_from() {
    for (name, sequence) in ONE_LETTER {
        let text = format!("ab {sequence} cd");
        let at = 3;
        let inside: Vec<usize> = (1..sequence.len()).filter(|place| sequence.is_char_boundary(*place)).collect();
        for place in inside {
            let from_the_left = pick(&text, 0, at + place);
            let from_the_right = pick(&text, text.len(), at + place);
            assert_eq!(from_the_left.words(), format!("ab {sequence}"), "{name}: from the left, ending at the place {place} of it");
            assert_eq!(from_the_right.words(), format!("{sequence} cd"), "{name}: from the right, ending at the place {place} of it");
        }
    }
}

#[test]
fn a_double_press_on_a_sequence_takes_it_whole_from_each_of_its_places() {
    for (name, sequence) in ONE_LETTER {
        if *sequence == "\r\n" {
            // A line break is a blank, and a run of blanks is one run (`a_double_press_takes_the_word_the_run_of_marks_or_the_run_of_blanks_it_is_in`).
            continue;
        }
        let text = format!("ab {sequence} cd");
        for place in 0..=sequence.len() {
            if place == sequence.len() {
                // The place after it is the blank that follows.
                assert_eq!(word_at(&text, 3 + place), (3 + place, 3 + place + 1), "{name}: the place after it is the blank's");
                continue;
            }
            let (from, to) = word_at(&text, 3 + place);
            assert_eq!(&text[from..to], *sequence, "{name}: a double press at its place {place}");
        }
    }
}

#[test]
fn the_bar_copies_a_sequence_whole_with_the_words_round_it_and_without_the_blanks_round_them() {
    for (name, sequence) in ONE_LETTER {
        let line = format!("ab {sequence} cd");
        assert_eq!(words(&line).as_deref(), Some(line.as_str()), "{name}: a line that holds it is copied byte for byte");
        // Over more than one line the blanks before the first word are kept (the line break of the sequence makes two).
        let indent = if sequence.contains('\n') { "  " } else { "" };
        assert_eq!(words(&format!("  {line}\n\n")).as_deref(), Some(format!("{indent}{line}").as_str()), "{name}: less the blanks round the line");
        if *sequence != "\r\n" {
            assert_eq!(words(&format!("\n {sequence} \u{2003}")).as_deref(), Some(*sequence), "{name}: alone, with the blanks round it gone");
        }
    }
}

#[test]
fn a_blank_that_a_mark_stands_on_is_one_letter_with_it_and_the_bar_keeps_the_two_together() {
    // A space with an accent on it is drawn as an accent that stands alone; a joiner, a variation selector or a sign of a Hindi syllable after a blank join it as well. To the pointer they are one letter, and the
    // blanks that the bar takes off the front of a selection are the blanks of its lines, not the base of a letter.
    // (A tab is a control to the table of clusters, and nothing joins to a control: it is no base of a letter.)
    for blank in [" ", "\u{a0}", "\u{2003}", "\u{3000}"] {
        for mark in ["\u{301}", "\u{200d}", "\u{fe0f}", "\u{20e3}", "\u{94d}", "\u{e34}"] {
            let letter = format!("{blank}{mark}");
            assert_eq!(letter.graphemes(true).count(), 1, "{letter:?} is one letter");
            let alone = format!("{letter}x");
            assert_eq!(words(&alone).as_deref(), Some(alone.as_str()), "{letter:?} then a letter: the blank is not trimmed off its mark");
            assert_eq!(words(&letter).as_deref(), Some(letter.as_str()), "{letter:?} by itself is a selection of one letter");
            let lines = format!("\n\n  {letter}x\ny\n");
            assert_eq!(words(&lines).as_deref(), Some(format!("  {letter}x\ny").as_str()), "{letter:?} at the front of the first line of two: the blank lines above go, its way in and the letter do not");
        }
    }
}

#[test]
fn a_mark_that_goes_before_the_letter_after_it_keeps_the_blank_that_it_holds_at_the_end_of_a_selection() {
    // The Arabic number sign is written before the number that it is over, and a blank after it is one letter with it (a sign that a space follows, in a selection that ends there).
    for blank in [" ", "\u{a0}", "\u{2003}"] {
        let held = format!("\u{600}{blank}");
        assert_eq!(held.graphemes(true).count(), 1);
        let selected = format!("total {held}\n");
        assert_eq!(words(&selected).as_deref(), Some(format!("total {held}").as_str()), "{blank:?} after the sign");
        assert_eq!(words(&held).as_deref(), Some(held.as_str()), "{blank:?} after the sign, alone");
    }
}

#[test]
fn the_trim_of_the_bar_never_cuts_inside_a_letter_of_a_text_made_of_the_pieces_that_tear() {
    // Every text of up to three pieces: the letters of three widths, every kind of blank and break, the marks and joiners, the halves of a flag, a key cap, the parts of a Hangul syllable.
    const PIECES: &[&str] = &[
        "a", "\u{e9}", "\u{65e5}", "\u{1f600}", " ", "\t", "\n", "\r", "\u{a0}", "\u{2003}", "\u{301}", "\u{200d}", "\u{fe0f}", "\u{1f468}", "\u{1f1f7}", "\u{1f1fa}", "\u{20e3}", "\u{600}",
        "\u{1100}", "\u{1161}",
    ];
    let mut all = vec![String::new()];
    let mut layer = vec![String::new()];
    for _ in 0..3 {
        layer = layer.iter().flat_map(|base| PIECES.iter().map(move |piece| format!("{base}{piece}"))).collect();
        all.extend(layer.iter().cloned());
    }
    let mut seen = 0;
    for selected in all {
        let core = selected.trim();
        match words(&selected) {
            None => assert!(core.is_empty(), "{selected:?}: words that were selected, none left"),
            Some(kept) => {
                assert!(!core.is_empty(), "{selected:?}: nothing but blanks, and words are left");
                assert_eq!(kept.trim(), core, "{selected:?}: the words between the blanks are kept to the byte");
                let ends_at_the_trim = |at: &usize| at + kept.len() >= selected.trim_end().len();
                let at = selected.match_indices(kept.as_str()).map(|(at, _)| at).find(ends_at_the_trim).expect("what is kept is a part of what was selected");
                assert!(crate::graphemes::is_edge(&selected, at) && crate::graphemes::is_edge(&selected, at + kept.len()), "{selected:?}: {kept:?} is cut inside a letter");
                seen += 1;
            }
        }
    }
    assert!(seen > 5_000, "a good many of the texts have words: {seen}");
}
