//! What a person is shown by the toast of a banner, read back from its document (`reader_tests`) and not looked for in it as text: words that are within the lengths come back as they went in, words that
//! are not are cut at the edge of a letter, a button comes back with its own label and its own id, and a line that says nothing is not a line. The documents of ordinary banners are spelled out here, word
//! by word, and the one that `xml` writes for them must be the same to the byte. Nothing is posted to the system and nothing is written anywhere.

use super::reader_tests::{Seen, read_back};
use super::*;
use crate::notify_verb::{banner_title, plain, title_and_tab};
use crate::testkit::hostile;

/// What a reader makes of the toast for these words; a document that is not well formed fails the test, and says which.
fn seen(title: &str, body: &str, buttons: &[(&str, &str)]) -> Seen {
    let toast = xml(title, body, buttons);
    read_back(&toast).unwrap_or_else(|why| panic!("{why}: {toast}"))
}

/// The five letters that a document writes as names, written so: a second way of doing what `escaped` does, for the documents that are spelled out here.
fn spelled(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// `text` with a space for each letter that a document of XML 1.0 may not hold, taken from the numbers of the specification and not from `clean`.
fn what_a_document_can_hold(text: &str) -> String {
    text.chars().map(|letter| if matches!(letter, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}') { ' ' } else { letter }).collect()
}

/// Banners of ordinary words, put together from the pieces that the program puts them together from: the name of an agent, the words it said, and the tab and the folder that they are about
/// (`notify_verb::banner_title`; the body is the words, a joint and the folder). Each is within the lengths of a toast.
fn ordinary_banners() -> Vec<(String, String)> {
    let agents = ["Claude Code", "Codex", "Cursor Agent", "Gemini CLI", "Shell", "Помощник", "エージェント"];
    let said = [
        "Finished after 4 min",
        "Needs your answer",
        "Permission: cargo",
        "Run `cargo test`?",
        "Edit src/main.rs",
        "Rate limit: back at 14:30",
        "Failed with exit code 101",
        "Done: 3 files changed, 1 test added",
        "Готово: изменено 3 файла",
        "テストが完了しました",
        "Все тесты пройдены",
        "Don't stop; it's 100% fine!",
        "Build #42 (release) - ok",
    ];
    let places = ["cursio", "my project", "проект", "日本語", "api-gateway", r"C:\Users\me\src"];
    let mut banners = Vec::new();
    for agent in agents {
        for words in said {
            for place in places {
                banners.push((banner_title(Some(place), Some(agent)), format!("{words} \u{b7} {place}")));
            }
        }
    }
    banners
}

/// The lists of buttons that banners have, and a list with the labels of another script: each button as its id and its label.
const BUTTON_SETS: [&[(&str, &str)]; 5] = [
    &[],
    &[("open", "Open")],
    &[("allow", "Allow"), ("deny", "Deny"), ("open", "Open")],
    &[("continue", "Continue"), ("continue_all", "Continue all 3"), ("open", "Open")],
    &[("allow", "Разрешить"), ("deny", "Отклонить"), ("open", "Открыть")],
];

#[test]
fn the_toast_of_an_ordinary_banner_is_the_document_that_is_spelled_out_for_it_to_the_byte() {
    let banners = ordinary_banners();
    assert!(banners.len() > 500, "{} banners", banners.len());
    for (title, body) in &banners {
        assert!(title.chars().count() <= TITLE_LETTERS && body.chars().count() <= TEXT_LETTERS, "{title:?}, {body:?} are within the lengths of a toast");
        for buttons in BUTTON_SETS {
            let actions = if buttons.is_empty() {
                String::new()
            } else {
                let each: String = buttons.iter().map(|(id, label)| format!(r#"<action content="{}" arguments="{}"/>"#, spelled(label), spelled(id))).collect();
                format!("<actions>{each}</actions>")
            };
            let want = format!(
                r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual>{actions}<audio silent="true"/></toast>"#,
                spelled(title),
                spelled(body)
            );
            let toast = xml(title, body, buttons);
            assert_eq!(toast, want, "{title:?}, {body:?}, {buttons:?}");
            let shown = read_back(&toast).unwrap_or_else(|why| panic!("{why}: {toast}"));
            assert_eq!(shown.texts, [title.as_str(), body.as_str()], "{toast}");
            let given: Vec<(String, String)> = buttons.iter().map(|(id, label)| (label.to_string(), id.to_string())).collect();
            assert_eq!(shown.actions, given, "{toast}");
            assert_eq!(shown.silent.as_deref(), Some("true"), "the program plays its own tones: {toast}");
        }
    }
}

#[test]
fn the_words_that_the_program_made_plain_are_shown_as_they_are_and_nothing_is_left_of_what_has_no_words() {
    for (name, text) in hostile::texts() {
        for long in [text.clone(), hostile::long_of(&text, 3 * TEXT_LETTERS)] {
            let (title, body) = (plain(&long, TITLE_LETTERS), plain(&long, TEXT_LETTERS));
            let mut want = vec![if title.is_empty() { DISPLAY_NAME } else { title.as_str() }];
            if !body.is_empty() {
                want.push(&body);
            }
            assert_eq!(seen(&title, &body, &[]).texts, want, "`{name}`, {} letters", long.chars().count());
        }
    }
}

#[test]
fn a_text_is_cut_by_the_toast_where_the_programs_own_words_are_cut() {
    for (name, text) in hostile::texts() {
        let flat = plain(&text, 1000);
        if flat.is_empty() {
            continue;
        }
        let long = hostile::long_of(&flat, 3 * TEXT_LETTERS);
        for most in [TITLE_LETTERS, TEXT_LETTERS] {
            assert_eq!(fit(&long, most), plain(&long, most), "`{name}` cut to {most}");
        }
    }
}

#[test]
fn a_title_and_a_body_of_any_text_are_cut_by_whole_clusters_within_their_lengths() {
    for (name, text) in hostile::texts() {
        for long in [text.clone(), hostile::long_of(&text, 3 * TEXT_LETTERS)] {
            let base = what_a_document_can_hold(&long);
            // A text that is blanks only has no lines: what is shown for it is asked of the tests of the lines that say nothing.
            if base.trim().is_empty() {
                continue;
            }
            let shown = seen(&long, &long, &[]);
            let [title, body] = &shown.texts[..] else { panic!("`{name}`: a title and a body, and not {:?}", shown.texts) };
            hostile::assert_cut_whole(&base, TITLE_LETTERS, title);
            hostile::assert_cut_whole(&base, TEXT_LETTERS, body);
        }
    }
}

/// Clusters that a count of letters can end inside of, each with what it is: the first four are those that the helpers of the tests tear, the rest are of the scripts that make a letter of
/// several parts, which a count of bytes or of code points tears as well.
const CLUSTERS: [(&str, &str); 12] = [
    ("a flag", "\u{1f1f7}\u{1f1fa}"),
    ("a family", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}"),
    ("a letter with its accent", "e\u{301}"),
    ("a key cap", "1\u{fe0f}\u{20e3}"),
    ("a person at work, with a skin tone", "\u{1f469}\u{1f3fd}\u{200d}\u{1f4bb}"),
    ("the flag of England, made of tags", "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}"),
    ("a letter under a stack of marks", "z\u{335}\u{321}\u{31b}\u{353}"),
    ("a letter of Vietnamese, taken apart", "e\u{323}\u{302}"),
    ("a syllable of Hangul, in its parts", "\u{1112}\u{1161}\u{11ab}"),
    ("a syllable of Thai", "\u{e01}\u{e36}\u{e49}"),
    ("an Arabic letter with its marks", "\u{628}\u{64e}\u{651}"),
    ("a conjunct of Devanagari", "\u{915}\u{94d}\u{937}"),
];

#[test]
fn a_cluster_at_the_cut_is_whole_or_not_there_in_a_title_and_in_a_body() {
    for (in_title, most) in [(true, TITLE_LETTERS), (false, TEXT_LETTERS)] {
        for (what, cluster) in CLUSTERS {
            let size = cluster.chars().count();
            // The ellipsis is one of the letters, so the text is cut after `most - 1`: the cluster ends there, or has the cut inside it.
            for inside in 1..=size {
                let fill = "x".repeat(most - 1 - inside);
                let line = format!("{fill}{cluster}tail");
                let kept = if inside == size { format!("{fill}{cluster}") } else { fill };
                let shown = if in_title { seen(&line, "b", &[]) } else { seen("t", &line, &[]) };
                let said = &shown.texts[usize::from(!in_title)];
                assert_eq!(*said, format!("{kept}{ELLIPSIS}"), "{what}, {inside} of its {size} letters inside the cut, in the {}", if in_title { "title" } else { "body" });
                assert!(said.chars().count() <= most, "{what}: {} letters", said.chars().count());
            }
        }
    }
}

#[test]
fn a_text_that_is_taken_apart_is_cut_sooner_than_one_put_together_and_neither_is_torn() {
    let composed = seen(&"\u{e9}".repeat(100), "b", &[]).texts.remove(0);
    assert_eq!(composed, format!("{}{ELLIPSIS}", "\u{e9}".repeat(TITLE_LETTERS - 1)));
    // The count is of letters, and a letter with its accent apart is two: 79 are asked for, which is 39 whole ones and half of another that is left out.
    let apart = seen(&"e\u{301}".repeat(100), "b", &[]).texts.remove(0);
    assert_eq!(apart, format!("{}{ELLIPSIS}", "e\u{301}".repeat((TITLE_LETTERS - 1) / 2)));
    // A text that is exactly as long as the count is whole, in either form, and one letter more is cut.
    let whole = "e\u{301}".repeat(TEXT_LETTERS / 2);
    assert_eq!(seen("t", &whole, &[]).texts[1], whole);
    assert_eq!(seen("t", &format!("{whole}x"), &[]).texts[1], format!("{}{ELLIPSIS}", "e\u{301}".repeat((TEXT_LETTERS - 1) / 2)));
}

#[test]
fn a_banner_with_nothing_to_read_in_a_line_has_no_such_line_and_a_title_that_says_nothing_is_the_name_of_the_program() {
    for blank in ["", " ", "\t", "\n", "\r\n \r\n", "\u{a0}", "\u{2003}\u{3000}", "\u{1}", "\u{0}\u{8}\u{1f}", "\u{fffe}\u{ffff}"] {
        assert_eq!(seen("Claude Code", blank, &[]).texts, ["Claude Code"], "the body {blank:?} says nothing, so it is no line");
        assert_eq!(seen(blank, "Done", &[]).texts, [DISPLAY_NAME, "Done"], "the title {blank:?} says nothing, so the program names the banner");
        assert_eq!(seen(blank, blank, &[]).texts, [DISPLAY_NAME], "a banner of blanks is the one line");
    }
    // A word with blanks round it is a line, and the word is in it.
    let shown = seen("  a  ", "\n b \n", &[]);
    assert!(shown.texts[0].contains('a') && shown.texts[1].contains('b'), "{:?}", shown.texts);
}

#[test]
fn the_lines_of_a_body_come_back_in_their_order_and_a_cut_never_leaves_half_a_line_end() {
    let lines = "first line\nsecond line\n\nfourth line";
    assert_eq!(seen("t", lines, &[]).texts[1], lines, "a blank line is a line");
    assert_eq!(seen("t", "one\r\ntwo\rthree\nfour", &[]).texts[1], "one\ntwo\nthree\nfour", "the reader makes each line end one kind");
    let exact = "a\n".repeat(TEXT_LETTERS / 2);
    assert_eq!(seen("t", &exact, &[]).texts[1], exact, "lines that take exactly the count are whole");
    // A pair of line ends is one cluster, so the cut is before the pair or after it and never between its two letters.
    let pairs = "a\r\n".repeat(TEXT_LETTERS);
    let cut = &seen("t", &pairs, &[]).texts[1];
    assert!(cut.ends_with("a\u{2026}") && !cut.contains('\r'), "{cut:?}");
    assert_eq!(cut.matches('\n').count(), (TEXT_LETTERS - 1) / 3, "{cut:?}");
    assert!(cut.chars().count() <= TEXT_LETTERS);
}

#[test]
fn each_mark_of_punctuation_and_each_separator_comes_back_as_it_went_in() {
    let marks: Vec<char> = ('\u{21}'..='\u{7e}')
        .chain('\u{a1}'..='\u{bf}')
        .chain(['\u{d7}', '\u{f7}'])
        .chain('\u{2010}'..='\u{2027}')
        .chain('\u{2030}'..='\u{205e}')
        .chain('\u{3001}'..='\u{3003}')
        .chain('\u{3008}'..='\u{3011}')
        .chain('\u{ff01}'..='\u{ff0f}')
        .chain(['\u{85}', '\u{a0}', '\u{1680}', '\u{2002}', '\u{2009}', '\u{200a}', '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}'])
        .collect();
    assert!(marks.len() > 200, "{} marks", marks.len());
    for mark in marks {
        let (title, body, id, label) = (format!("a{mark}b"), format!("c{mark}d"), format!("i{mark}"), format!("l{mark}"));
        let shown = seen(&title, &body, &[(id.as_str(), label.as_str())]);
        assert_eq!(shown.texts, [title.as_str(), body.as_str()], "{mark:?}");
        assert_eq!(shown.actions, [(label, id)], "{mark:?}");
    }
}

#[test]
fn the_joint_of_a_title_and_of_a_body_comes_back_apart_as_it_was_put_together() {
    for (tab, words) in [("api", "Build done"), ("web app", "Tests: 3 failed"), ("\u{1f600}", "Deploy \u{2192} prod"), ("проект", "Готово"), ("a & b", "x < y"), ("\"q\"", "it's done")] {
        let title = banner_title(Some(tab), Some(words));
        let said = seen(&title, "b", &[]).texts.remove(0);
        assert_eq!(said, title, "the title of {tab:?} and {words:?}");
        assert_eq!(title_and_tab(&said), (words, Some(tab)), "taken apart again");
        // The body of a banner ends with its folder after the same joint.
        let body = format!("{words} \u{b7} {tab}");
        let said = seen("t", &body, &[]).texts.remove(1);
        assert_eq!(said.rsplit_once(" \u{b7} "), Some((words, tab)), "the body of {tab:?} and {words:?}");
    }
}

#[test]
fn a_title_that_is_cut_and_a_body_that_is_cut_are_each_cut_on_their_own_and_a_button_is_never_cut() {
    let (title, body, long_label) = ("t".repeat(TITLE_LETTERS + 40), "b".repeat(TEXT_LETTERS + 40), "c".repeat(300));
    let buttons = [("allow", "Allow\u{2026}"), ("deny", "\u{2026}Deny"), ("open", "Open \u{b7} now"), ("continue_all", long_label.as_str())];
    let shown = seen(&title, &body, &buttons);
    let cut = |letter: &str, most: usize| format!("{}{ELLIPSIS}", letter.repeat(most - 1));
    assert_eq!(shown.texts, [cut("t", TITLE_LETTERS), cut("b", TEXT_LETTERS)]);
    let given: Vec<(String, String)> = buttons.iter().map(|(id, label)| (label.to_string(), id.to_string())).collect();
    assert_eq!(shown.actions, given, "a label is as long as it was given, and its ids too");
    // A title at its length and a body over it, and the other way round: the one that fits is whole, and the one that does not is cut.
    let (fits_title, fits_body) = ("t".repeat(TITLE_LETTERS), "b".repeat(TEXT_LETTERS));
    assert_eq!(seen(&fits_title, &body, &[]).texts, [fits_title.clone(), cut("b", TEXT_LETTERS)]);
    assert_eq!(seen(&title, &fits_body, &[]).texts, [cut("t", TITLE_LETTERS), fits_body.clone()]);
    assert_eq!(seen(&fits_title, &fits_body, &[]).texts, [fits_title, fits_body]);
}

#[test]
fn a_cut_never_leaves_half_of_a_name_for_a_letter_of_markup_and_such_letters_in_a_button_come_back_whole() {
    for letter in ["&", "<", ">", "\"", "'", "&amp;", "]]>"] {
        let (title, body) = (letter.repeat(100), letter.repeat(300));
        let shown = seen(&title, &body, &[(title.as_str(), body.as_str())]);
        let kept = |most: usize, text: &str| format!("{}{ELLIPSIS}", text.chars().take(most - 1).collect::<String>());
        assert_eq!(shown.texts, [kept(TITLE_LETTERS, &title), kept(TEXT_LETTERS, &body)], "{letter:?}");
        assert_eq!(shown.actions, [(body, title)], "{letter:?} in a label and an id");
    }
}

#[test]
fn the_buttons_that_stay_are_the_first_five_and_each_label_is_beside_its_own_id() {
    let many: Vec<(String, String)> = (1..=8).map(|n| (format!("id{n}"), format!("Label {n} \u{b7} \"q\" & <b>"))).collect();
    let buttons: Vec<(&str, &str)> = many.iter().map(|(id, label)| (id.as_str(), label.as_str())).collect();
    for count in 0..=8 {
        let asked: Vec<(String, String)> = many.iter().take(count.min(MOST_BUTTONS)).map(|(id, label)| (label.clone(), id.clone())).collect();
        assert_eq!(seen("t", "b", &buttons[..count]).actions, asked, "{count} asked for");
    }
}

#[test]
fn the_id_of_a_button_comes_back_as_it_was_given_with_a_tab_or_a_line_end_in_it_too() {
    // A reader gives a tab or a line end that stands in a value as a space, and what a press hands back is the id, so an id is written so that it reads as it was given.
    for id in ["allow", "continue_all", "a b", "a  b", "tab\there", "two\nlines", "a\rb", "a\r\nb", "\tlead", "trail\n", "all\t\r\n\u{85}\u{2028}", "x&y<z>\"'\t"] {
        let shown = seen("t", "b", &[(id, "Label")]);
        assert_eq!(shown.actions, [("Label".to_string(), id.to_string())], "{id:?}");
    }
}

#[test]
fn a_title_or_a_body_of_marks_that_show_nothing_is_no_title_and_no_body_whether_it_is_short_or_cut() {
    // The marks that a banner never shows (`graphemes::is_unseen`): the zero-width ones, the marks that turn a line round and the byte order mark, alone, together and among blanks.
    for invisible in ["\u{200b}", "\u{200c}\u{200d}", "\u{200e}\u{200f}", "\u{2060}", "\u{2064}", "\u{202a}\u{202e}", "\u{2066}\u{2069}", "\u{feff}", "\u{61c}", " \u{200b}\t\u{feff}\n"] {
        let long = invisible.repeat(3 * TEXT_LETTERS);
        for (said, what) in [(invisible, "a short one"), (long.as_str(), "one that is cut")] {
            assert_eq!(seen(said, "Done", &[]).texts, [DISPLAY_NAME, "Done"], "the title is {invisible:?}, {what}");
            assert_eq!(seen("Claude Code", said, &[]).texts, ["Claude Code"], "the body is {invisible:?}, {what}");
            assert_eq!(seen(said, said, &[]).texts, [DISPLAY_NAME], "the title and the body are {invisible:?}, {what}");
        }
    }
}

#[test]
fn a_title_or_a_body_of_blanks_alone_is_no_line_however_long_it_is() {
    for blank in [" ", "\t", "\n", "\r\n", "\u{a0}", "\u{2003}", "\u{3000}", "\u{1}", "\u{fffe}"] {
        let long = blank.repeat(3 * TEXT_LETTERS);
        assert_eq!(seen(&long, "Done", &[]).texts, [DISPLAY_NAME, "Done"], "a title of {blank:?} over and over");
        assert_eq!(seen("Claude Code", &long, &[]).texts, ["Claude Code"], "a body of {blank:?} over and over");
    }
}

#[test]
fn a_line_with_a_word_in_it_is_a_line_whatever_marks_that_show_nothing_stand_in_it_or_round_it() {
    for words in ["a\u{200b}b", "\u{200b}a", "a\u{feff}", "\u{200b}a\u{200b}", "\u{1f468}\u{200d}\u{1f469}", "\u{b7}", "\u{2026}", ".", "0", "\u{202e}x", "\u{200b} y "] {
        assert_eq!(seen(words, words, &[]).texts, [words, words], "{words:?}");
    }
    // A text that begins with marks that show nothing has its words, and it is cut as any text is.
    let long = format!("{}{}", "\u{200b}".repeat(10), "w".repeat(3 * TEXT_LETTERS));
    for (shown, most) in [(seen(&long, "b", &[]).texts.remove(0), TITLE_LETTERS), (seen("t", &long, &[]).texts.remove(1), TEXT_LETTERS)] {
        assert!(shown.ends_with(&format!("w{ELLIPSIS}")) && shown.chars().count() == most, "{shown:?}");
    }
}

#[test]
fn a_label_with_a_tab_or_a_line_end_in_it_is_shown_with_a_space_in_the_place_of_each_and_one_for_a_pair() {
    for (given, shown) in [("Allow\tonce", "Allow once"), ("Allow\nonce", "Allow once"), ("Allow\r\nonce", "Allow once"), ("Allow\ronce", "Allow once"), ("Allow\n\nonce", "Allow  once"), ("Allow once", "Allow once")] {
        assert_eq!(seen("t", "b", &[("id", given)]).actions, [(shown.to_string(), "id".to_string())], "{given:?}");
    }
}
