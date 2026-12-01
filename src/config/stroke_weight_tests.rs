//! `font.stroke_weight` (his A1163d, "the same thing twice"): one word of how thick the strokes of the text are, in the place of `weight`, `thicken` and `thin`, which said it in three rows. The word is
//! read in any case, a value that is none costs that key and not the file, a file that has only the older keys is read as it always was (and shows the word it comes to), a word that is said is the
//! whole word, and a press writes it and takes the older keys out. What a pane is drawn at for each is `termfont` (`Look::of`).

use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};
use crate::font_cells::{StrokeWeight, Thicken, Thin};
use crate::testkit::small::{load_config as load};

fn font(text: &str) -> FontConfig {
    Config::parse(&format!("[font]\n{text}\n")).unwrap().font
}

#[test]
fn a_file_that_says_nothing_has_no_word_and_its_strokes_are_normal() {
    for text in ["", "[font]\nsize = 13\n", TEMPLATE] {
        let font = Config::parse(text).unwrap().font;
        assert_eq!(font.stroke_weight, None, "{text:?}");
        assert_eq!(font.stroke(), StrokeWeight::Normal, "{text:?}");
        assert_eq!(font.strokes(), (FontWeight::Regular, 0, Thicken::Off), "{text:?}");
    }
    assert_eq!(Config::default().font.stroke_weight, None);
}

#[test]
fn the_three_words_are_read_in_any_case_and_each_is_what_the_older_word_for_it_was() {
    for (text, want) in [
        ("\"thinner\"", StrokeWeight::Thinner),
        ("\"normal\"", StrokeWeight::Normal),
        ("\"thicker\"", StrokeWeight::Thicker),
        ("\"THICKER\"", StrokeWeight::Thicker),
        ("\" Thinner \"", StrokeWeight::Thinner),
    ] {
        let font = font(&format!("stroke_weight = {text}"));
        assert_eq!(font.stroke_weight, Some(want), "stroke_weight = {text}");
        assert_eq!(font.stroke(), want);
    }
    // Thinner is the step that `thin = "light"` was and Thicker is the stroke that `thicken = "light"` was.
    assert_eq!(font("stroke_weight = \"thinner\"").strokes(), (FontWeight::Regular, Thin::Light.steps(), Thicken::Off));
    assert_eq!(font("stroke_weight = \"thicker\"").strokes(), (FontWeight::Regular, 0, Thicken::Light));
    assert_eq!(font("stroke_weight = \"normal\"").strokes(), (FontWeight::Regular, 0, Thicken::Off));
}

#[test]
fn a_value_that_is_none_costs_that_key_and_not_the_file_and_the_older_keys_are_read_instead() {
    for wrong in ["\"thin\"", "\"\"", "\"heavy\"", "3", "1.5", "true", "[\"thicker\"]", "{ a = 1 }"] {
        let (config, problem) = load("stroke-weight-wrong", &format!("[font]\nstroke_weight = {wrong}\nthicken = \"strong\"\nsize = 15\n"));
        let problem = problem.unwrap_or_else(|| panic!("{wrong}: the mistake is told"));
        assert!(problem.contains("font.stroke_weight"), "{wrong}: the line says which key: {problem}");
        assert_eq!(config.font.stroke_weight, None, "{wrong}: the key has its default");
        assert_eq!(config.font.size, 15.0, "{wrong}: the key beside it is used");
        assert_eq!(config.font.stroke(), StrokeWeight::Thicker, "{wrong}: the older key that is there is read as it always was");
    }
}

#[test]
fn the_older_keys_are_read_as_they_always_were_while_the_word_is_not_said_and_show_the_word_they_come_to() {
    for (text, word, lighter, thicken, weight) in [
        ("", StrokeWeight::Normal, 0, Thicken::Off, FontWeight::Regular),
        ("thin = \"light\"", StrokeWeight::Thinner, 100, Thicken::Off, FontWeight::Regular),
        ("thin = \"strong\"", StrokeWeight::Thinner, 200, Thicken::Off, FontWeight::Regular),
        ("thicken = \"light\"", StrokeWeight::Thicker, 0, Thicken::Light, FontWeight::Regular),
        ("thicken = \"strong\"", StrokeWeight::Thicker, 0, Thicken::Strong, FontWeight::Regular),
        ("weight = \"light\"", StrokeWeight::Thinner, 0, Thicken::Off, FontWeight::Light),
        ("weight = \"medium\"", StrokeWeight::Thicker, 0, Thicken::Off, FontWeight::Medium),
        ("weight = 350", StrokeWeight::Thinner, 0, Thicken::Off, FontWeight::Custom(350)),
        ("weight = 700", StrokeWeight::Thicker, 0, Thicken::Off, FontWeight::Custom(700)),
        ("weight = 400", StrokeWeight::Normal, 0, Thicken::Off, FontWeight::Regular),
        // Keys that push both ways come to Normal in the row, and a pane is still drawn as the keys say.
        ("weight = \"medium\"\nthin = \"light\"", StrokeWeight::Normal, 100, Thicken::Off, FontWeight::Medium),
        ("thicken = \"light\"\nthin = \"light\"", StrokeWeight::Normal, 100, Thicken::Light, FontWeight::Regular),
    ] {
        let font = font(text);
        assert_eq!(font.stroke_weight, None, "{text:?}");
        assert_eq!(font.stroke(), word, "{text:?}: the word that the row shows");
        assert_eq!(font.strokes(), (weight, lighter, thicken), "{text:?}: what a pane is drawn with");
    }
}

#[test]
fn a_word_that_is_said_is_the_whole_word_and_the_older_keys_are_not_looked_at() {
    for (text, word) in [
        ("stroke_weight = \"normal\"\nthicken = \"strong\"", StrokeWeight::Normal),
        ("stroke_weight = \"thicker\"\nthin = \"strong\"\nweight = \"light\"", StrokeWeight::Thicker),
        ("stroke_weight = \"thinner\"\nweight = \"medium\"\nthicken = \"light\"", StrokeWeight::Thinner),
    ] {
        let font = font(text);
        assert_eq!(font.stroke(), word, "{text:?}");
        assert_eq!(font.strokes(), (FontWeight::Regular, word.lighter_by(), word.thicken()), "{text:?}: a pane is drawn by the word alone");
    }
}

// The terminal's drawing is a part of the window, so a build without it has no pane to compare.
#[cfg(feature = "gui")]
#[test]
fn a_pane_is_drawn_by_the_word_as_it_was_by_the_older_key_that_the_word_stands_for() {
    let look = |text: &str| crate::termfont::Look::of(&font(text), &[]);
    // Thinner is the lighter face that `thin = "light"` drew, Thicker is the second stroke of `thicken = "light"`, and Normal is neither.
    assert_eq!(look("stroke_weight = \"thinner\""), look("thin = \"light\""));
    assert_eq!(look("stroke_weight = \"thicker\""), look("thicken = \"light\""));
    assert_eq!(look("stroke_weight = \"normal\""), look(""));
    assert_ne!(look("stroke_weight = \"thinner\""), look(""));
    assert_ne!(look("stroke_weight = \"thicker\""), look(""));
}

#[test]
fn a_press_writes_the_word_and_takes_the_three_older_keys_out_and_the_rest_of_the_file_stays() {
    let own = "# mine\ntheme = \"dark\"\n\n[font]\nsize = 14 # points\nweight = \"medium\"\nthicken = \"strong\"\nthin = \"light\"\n\n[terminal]\nscrollback = 5000\n";
    for how in StrokeWeight::ALL {
        let text = apply(own, &Pick::StrokeWeight(how).changes()).unwrap();
        let font = Config::parse(&text).unwrap().font;
        assert_eq!((font.stroke_weight, font.stroke()), (Some(how), how), "{text}");
        assert_eq!((font.weight, font.thicken, font.thin), (FontWeight::Regular, Thicken::Off, Thin::Off), "the three older keys are out: {text}");
        assert_eq!(font.size, 14.0, "{text}");
        assert!(text.contains("# mine") && text.contains("# points") && text.contains("scrollback = 5000"), "{text}");
        assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("stroke_weight")).count(), 1, "the key is in the file once: {text}");
        for older in ["weight = ", "thicken = ", "thin = "] {
            assert!(!text.lines().any(|line| line.trim_start().starts_with(older)), "{older} is not in the file: {text}");
        }
    }
    assert_eq!(
        Pick::StrokeWeight(StrokeWeight::Thicker).changes(),
        [
            Change::Set { table: "font", key: "stroke_weight", value: Setting::Text("thicker".into()) },
            Change::Unset { table: "font", key: "weight" },
            Change::Unset { table: "font", key: "thicken" },
            Change::Unset { table: "font", key: "thin" },
        ]
    );
    // A file that has none of the older keys is not hurt by taking them out, and a file that began as the template reads back the word.
    for start in ["", crate::config::TEMPLATE] {
        let text = apply(start, &Pick::StrokeWeight(StrokeWeight::Thinner).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().font.stroke_weight, Some(StrokeWeight::Thinner), "{text}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_word_and_tell_the_older_three_in_a_comment() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# stroke_weight = ")).expect("stroke_weight is in the template");
    assert_eq!(line, "# stroke_weight = \"normal\"");
    // The line as a person turns it on: the `# ` taken off.
    assert_eq!(font(&line[2..]).stroke_weight, Some(StrokeWeight::Normal));
    let table = TEMPLATE.find("[font]").expect("the template has the table");
    assert!(TEMPLATE.find(line).unwrap() > table, "the key is in the [font] table");
    let reference = include_str!("../../docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[font]` |")).expect("the [font] row of docs/REFERENCE.md");
    for word in ["`stroke_weight`", "`thinner`", "`normal`", "`thicker`", "`weight`", "`thicken`", "`thin`"] {
        assert!(row.contains(word), "docs/REFERENCE.md says {word}: {row}");
    }
}
