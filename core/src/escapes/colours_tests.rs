//! The colours of a command's output that the Thread keeps (`colours_kept`), and what is left out of it as it always was (`build227`, L5).

use super::*;
use crate::escapes::without_escapes;

const ESC: &str = "\u{1b}";

fn kept(text: &str) -> String {
    colours_kept(text).into_owned()
}

#[test]
fn colours_stay_and_a_clipboard_code_in_the_middle_of_them_goes() {
    // The code that puts a text on the clipboard (`ESC ] 52 ; c ; ...`, ended by a bell or by ST) in the middle of coloured words.
    for end in ["\u{7}", "\u{1b}\\"] {
        let text = format!("{ESC}[31mred {ESC}]52;c;SGVsbG8={end}still red{ESC}[0m plain");
        assert_eq!(kept(&text), format!("{ESC}[31mred still red{ESC}[0m plain"));
    }
    // A window title, a link, a device string, a program string: gone, whole, with the words round them.
    for string in ["]0;a title\u{7}", "]8;;https://example.com\u{7}", "Pa device string\u{1b}\\", "_an app string\u{1b}\\", "^a private string\u{1b}\\"] {
        let text = format!("{ESC}[32mgreen {ESC}{string}words{ESC}[0m");
        assert_eq!(kept(&text), format!("{ESC}[32mgreen words{ESC}[0m"), "{string:?}");
    }
}

#[test]
fn every_sequence_that_is_no_colour_is_dropped_whole() {
    for other in ["[2A", "[3B", "[10;20H", "[2J", "[K", "[?25l", "[?1049h", "[6n", "[0 q", "[2;4r", "[1;2 m", "[?1m", "[<0;1;1M", "7", "8", "c", "(B", "=", ">"] {
        let text = format!("a{ESC}{other}b");
        assert_eq!(kept(&text), "ab", "{other:?}");
    }
    // What the grammar cuts short ends where it is cut, and the words after it are the person's.
    assert_eq!(kept(&format!("words{ESC}[31")), "words");
    assert_eq!(kept(&format!("{ESC}[31mred{ESC}")), format!("{ESC}[31mred"));
}

/// What the numbers of a colour sequence make of a plain style.
fn made(numbers: &[u32]) -> Style {
    let mut style = Style::default();
    style.apply(numbers);
    style
}

#[test]
fn the_codes_of_the_colours_are_read_as_a_terminal_reads_them() {
    let plain = Style::default();
    assert_eq!(made(&[]), plain);
    assert_eq!(made(&[0]), plain);
    assert_eq!(made(&[1]), Style { bold: true, ..plain });
    assert_eq!(made(&[2]), Style { dim: true, ..plain });
    assert_eq!(made(&[3]), Style { italic: true, ..plain });
    assert_eq!(made(&[4]), Style { underline: true, ..plain });
    assert_eq!(made(&[1, 3, 4]), Style { bold: true, italic: true, underline: true, ..plain });
    assert_eq!(made(&[1, 22]), plain);
    assert_eq!(made(&[2, 22]), plain);
    assert_eq!(made(&[3, 23]), plain);
    assert_eq!(made(&[4, 24]), plain);
    for n in 0..8u32 {
        assert_eq!(made(&[30 + n]).fg, Fg::Ansi(n as u8), "{}", 30 + n);
        assert_eq!(made(&[90 + n]).fg, Fg::Ansi(8 + n as u8), "{}", 90 + n);
    }
    assert_eq!(made(&[31, 39]), plain);
    assert_eq!(made(&[31, 0]), plain);
    assert_eq!(made(&[1, 31, 0, 32]), Style { fg: Fg::Ansi(2), ..plain });
    // The 256: the first sixteen are the colours of the terminal, the others are the palette.
    assert_eq!(made(&[38, 5, 1]).fg, Fg::Ansi(1));
    assert_eq!(made(&[38, 5, 15]).fg, Fg::Ansi(15));
    assert_eq!(made(&[38, 5, 16]).fg, Fg::Palette(16));
    assert_eq!(made(&[38, 5, 255]).fg, Fg::Palette(255));
    assert_eq!(made(&[38, 5, 256]).fg, Fg::Plain);
    assert_eq!(made(&[38, 5]).fg, Fg::Plain);
    assert_eq!(made(&[38, 2, 10, 20, 30]).fg, Fg::Rgb(10, 20, 30));
    assert_eq!(made(&[38, 2, 10, 20]).fg, Fg::Plain);
    assert_eq!(made(&[38, 2, 300, 20, 30]).fg, Fg::Plain);
    // What a command may say that is not drawn: a background, a reversal, a concealment, a blink, a line of its own colour. A colour that stands behind the numbers of
    // another kind is read through to its end, so that its numbers are not taken for codes.
    for ignored in [vec![41], vec![7], vec![8], vec![5], vec![9], vec![53], vec![48, 5, 1], vec![48, 2, 1, 2, 3], vec![58, 5, 1], vec![100], vec![49]] {
        assert_eq!(made(&ignored), plain, "{ignored:?}");
    }
    assert_eq!(made(&[48, 5, 1, 31]), Style { fg: Fg::Ansi(1), ..plain });
    assert_eq!(made(&[48, 2, 1, 2, 3, 1]), Style { bold: true, ..plain });
    assert_eq!(made(&[1, 38, 5, 200, 4]), Style { fg: Fg::Palette(200), bold: true, underline: true, dim: false, italic: false });
}

#[test]
fn a_colour_with_its_parts_after_colons_is_the_same_colour() {
    let style_of = |text: &str| {
        let mut style = Style::default();
        style.apply(&numbers_of(text));
        style
    };
    assert_eq!(style_of("\u{1b}[38:5:196m").fg, Fg::Palette(196));
    assert_eq!(style_of("\u{1b}[38:2:1:2:3m").fg, Fg::Rgb(1, 2, 3));
    assert_eq!(style_of("\u{1b}[38:2::1:2:3m").fg, Fg::Rgb(1, 2, 3));
    assert_eq!(style_of("\u{1b}[4:3m"), Style { underline: true, ..Style::default() });
    assert_eq!(style_of("\u{1b}[4;4:0m"), Style::default());
    assert_eq!(style_of("\u{1b}[48:2::1:2:3;1m"), Style { bold: true, ..Style::default() });
    assert_eq!(numbers_of("\u{1b}[m"), vec![0]);
    assert_eq!(numbers_of("\u{1b}[;31m"), vec![0, 31]);
    assert_eq!(numbers_of("\u{1b}[1;;3m"), vec![1, 0, 3]);
}

#[test]
fn only_a_sequence_of_numbers_and_m_is_a_colour() {
    for colour in ["\u{1b}[m", "\u{1b}[0m", "\u{1b}[1;31m", "\u{1b}[38;5;196m", "\u{1b}[38:2::1:2:3m", "\u{1b}[;m"] {
        assert!(is_colour(colour), "{colour:?}");
    }
    for other in ["\u{1b}[?1m", "\u{1b}[1 m", "\u{1b}[1;2H", "\u{1b}]0m", "\u{1b}m", "\u{1b}[<1m", "\u{1b}[1M", "\u{1b}[1"] {
        assert!(!is_colour(other), "{other:?}");
    }
}

#[test]
fn each_line_says_the_colour_it_began_in_again_so_that_a_line_is_read_by_itself() {
    assert_eq!(kept(&format!("{ESC}[31mone\ntwo{ESC}[0m\nthree")), format!("{ESC}[31mone\n{ESC}[0;31mtwo{ESC}[0m\nthree"));
    assert_eq!(kept(&format!("{ESC}[1;34mone\n\ntwo\n{ESC}[22mthree")), format!("{ESC}[1;34mone\n\n{ESC}[0;1;34mtwo\n{ESC}[22m{ESC}[0;34mthree"));
    assert_eq!(kept(&format!("{ESC}[38;5;196mone\ntwo")), format!("{ESC}[38;5;196mone\n{ESC}[0;38;5;196mtwo"));
    assert_eq!(kept(&format!("{ESC}[38;2;1;2;3mone\ntwo")), format!("{ESC}[38;2;1;2;3mone\n{ESC}[0;38;2;1;2;3mtwo"));
    // Plain words say nothing, whatever comes before.
    assert_eq!(kept(&format!("{ESC}[31mone{ESC}[0m\ntwo\nthree")), format!("{ESC}[31mone{ESC}[0m\ntwo\nthree"));
}

#[test]
fn what_is_left_without_its_colours_is_what_the_plain_reader_leaves() {
    let samples = [
        format!("{ESC}[31mred{ESC}[0m and {ESC}]0;title\u{7}words\nnext {ESC}[2Aline\r\nwindows\rlone return\u{7}bell\ttab"),
        format!("a{ESC}[1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30;31;32;33;34;35;36;37;38;39;40mb"),
        format!("{ESC}[31m{ESC}[32m{ESC}[33m{ESC}[0m"),
        format!("{ESC}[31m\n\n\n{ESC}[0m\n"),
        "no escapes at all\nand a second line".to_string(),
        "\u{9b}31mC1 introducer\u{9d}0;title\u{7} words".to_string(),
        format!("{ESC}(B{ESC}[m{ESC}7saved{ESC}8"),
        "ünï ✓ \u{1b}[38;5;4mcode\u{1b}[0m".to_string(),
    ];
    for text in samples {
        let plain = |text: &str| without_escapes(text).replace(['\u{7}'], "").replace("\r\n", "\u{0}").replace('\r', "").replace('\u{0}', "\r\n");
        assert_eq!(plain(&kept(&text)), plain(&text), "{text:?}");
    }
}

#[test]
fn words_with_no_escape_and_no_control_are_the_very_words_that_were_given() {
    for text in ["", "plain", "two\nlines\twith a tab", "ünï ✓", "crlf\r\nends"] {
        assert!(matches!(colours_kept(text), Cow::Borrowed(_)), "{text:?}");
    }
}

#[test]
fn a_text_that_paints_every_letter_keeps_the_colours_of_the_first_of_them_and_every_letter() {
    // 100,000 letters, each in a colour of its own: the sequences are kept to the bound and the letters all stay.
    let text: String = (0..100_000).map(|n| format!("{ESC}[3{}ma", n % 8)).collect();
    let out = kept(&text);
    assert_eq!(without_escapes(&out).len(), 100_000, "every letter stays");
    assert!(out.matches(ESC).count() <= MOST_COLOURS, "{} sequences", out.matches(ESC).count());
    // A line that does not stop: the colour is said again at the start of each line, at most as many times as the bound.
    let lines = format!("{ESC}[31m{}", "x\n".repeat(50_000));
    let out = kept(&lines);
    assert_eq!(without_escapes(&out).len(), 100_000);
    assert!(out.matches(ESC).count() <= MOST_COLOURS);
}

// ---- the lines with their runs --------------------------------------------------------------------------------------------

fn colour(n: u8) -> Style {
    Style { fg: Fg::Ansi(n), ..Style::default() }
}

/// The words and runs of what `inked_lines` makes of a text.
type Seen = Vec<(String, Vec<(usize, usize, Style)>)>;

fn inked(text: &str) -> Seen {
    inked_lines(text).into_iter().map(|line| (line.text, line.runs)).collect()
}

#[test]
fn a_line_is_its_words_and_the_runs_of_them_that_have_a_colour() {
    let bold_green = Style { fg: Fg::Ansi(2), bold: true, ..Style::default() };
    let text = format!("{ESC}[31mred{ESC}[0m plain\nsecond {ESC}[1;32mbold green{ESC}[0m");
    assert_eq!(inked(&text), vec![("red plain".to_string(), vec![(0, 3, colour(1))]), ("second bold green".to_string(), vec![(7, 17, bold_green)])]);
    // A run ends where the style changes, with no plain stretch between two of them and with one.
    let text = format!("{ESC}[31ma{ESC}[32mb{ESC}[0m c {ESC}[4md");
    let underline = Style { underline: true, ..Style::default() };
    assert_eq!(inked(&text), vec![("ab c d".to_string(), vec![(0, 1, colour(1)), (1, 2, colour(2)), (5, 6, underline)])]);
}

#[test]
fn a_clipboard_code_in_the_middle_of_a_colour_leaves_one_run_and_no_escape() {
    for end in ["\u{7}", "\u{1b}\\"] {
        let text = format!("{ESC}[31mred {ESC}]52;c;SGVsbG8={end}still red{ESC}[0m plain");
        let lines = inked_lines(&text);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "red still red plain");
        assert_eq!(lines[0].runs, vec![(0, 13, colour(1))], "one run, which the code did not cut in two");
        assert!(!lines[0].text.contains(['\u{1b}', '\u{7}']), "{:?}", lines[0].text);
    }
}

#[test]
fn a_line_that_has_no_colour_in_it_is_no_line_of_the_table() {
    assert!(inked_lines("plain words\nand more").is_empty());
    assert!(inked_lines(&format!("{ESC}[0mreset only\n{ESC}[m")).is_empty());
    assert!(inked_lines(&format!("{ESC}[31m{ESC}[0m")).is_empty(), "a colour that has no words");
    assert!(inked_lines(&format!("{ESC}[2Jmoves only{ESC}]0;title\u{7}")).is_empty());
    // The colour of a line that began on the line before is in the line.
    assert_eq!(inked(&format!("{ESC}[31mone\ntwo{ESC}[0m\nthree")), vec![("one".to_string(), vec![(0, 3, colour(1))]), ("two".to_string(), vec![(0, 3, colour(1))])]);
}

#[test]
fn the_lines_are_the_lines_that_a_card_makes_of_the_words() {
    // `str::lines` takes a carriage return that a line break follows, and the words of a line are what `without_escapes` leaves.
    let text = format!("{ESC}[31mone\r\ntwo{ESC}[0m\r\n");
    let lines = inked_lines(&text);
    assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), ["one", "two"]);
    for (line, words) in lines.iter().zip(without_escapes(&text).lines()) {
        assert_eq!(line.text, words);
    }
}

#[test]
fn the_table_is_bounded() {
    // Every letter in a colour of its own: no more runs than a line keeps, and the words are all there.
    let text: String = (0..1_000).map(|n| format!("{ESC}[3{}ma", n % 8)).collect();
    let lines = inked_lines(&text);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text.len(), 1_000);
    assert!(lines[0].runs.len() <= MOST_RUNS, "{} runs", lines[0].runs.len());
    // A line longer than a card keeps whole is drawn plain, and a text of many coloured lines tells the most that the table holds.
    assert!(inked_lines(&format!("{ESC}[31m{}", "x".repeat(MOST_INKED_LINE + 1))).is_empty());
    let many = format!("{ESC}[31m{}", "line\n".repeat(5_000));
    assert_eq!(inked_lines(&many).len(), MOST_INKED);
    // Every run is in the words, in order, apart, on the edges of letters.
    for line in inked_lines("\u{1b}[31mün\u{1b}[32mï\u{1b}[33m✓ ✓\u{1b}[0m") {
        let mut last = 0;
        for (start, end, style) in line.runs {
            assert!(last <= start && start < end && end <= line.text.len(), "{start}..{end} in {:?}", line.text);
            assert!(line.text.is_char_boundary(start) && line.text.is_char_boundary(end));
            assert!(!style.is_plain());
            last = end;
        }
    }
}
