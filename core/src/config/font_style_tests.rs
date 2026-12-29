//! The key `[font] style` (b3494): a face of the family by the name a font menu gives it. What an empty file says, what the file's names give, a name that is no
//! face's, a value of the wrong kind, the template that names the key, and the line that Settings writes for a choice.

use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};

#[test]
fn a_file_that_says_nothing_has_no_style_and_the_weight_decides_as_it_always_did() {
    assert_eq!(Config::default().font.style, "");
    assert_eq!(Config::parse("").unwrap().font.style, "");
    assert_eq!(Config::parse("[font]\nweight = \"light\"\n").unwrap().font.style, "", "the weight key does not name a face");
}

#[test]
fn a_name_is_kept_in_the_one_form_whatever_case_and_spacing_the_file_wrote_it_in() {
    for (written, kept) in [
        ("Regular", "Regular"),
        ("regular", "Regular"),
        ("  italic ", "Italic"),
        ("BOOK", "Regular"),
        ("light italic", "Light Italic"),
        ("LightItalic", "Light Italic"),
        ("extra-light", "Extra Light"),
        ("Semi Bold Oblique", "Semibold Italic"),
        ("Bold", "Bold"),
    ] {
        let config = Config::parse(&format!("[font]\nstyle = \"{written}\"\n")).unwrap();
        assert_eq!(config.font.style, kept, "{written:?}");
        assert_eq!(config.font.weight, FontWeight::Regular, "{written:?}: the weight key is not moved by a face");
    }
}

#[test]
fn a_name_that_is_no_face_is_left_out_and_the_rest_of_the_file_is_read() {
    let config = Config::parse("[font]\nsize = 15\nstyle = \"Fancy Condensed\"\nweight = \"light\"\n").unwrap();
    assert_eq!((config.font.style.as_str(), config.font.size, config.font.weight), ("", 15.0, FontWeight::Light));
}

#[test]
fn a_value_that_is_not_a_word_is_a_mistake_on_its_own_line_and_costs_only_that_key() {
    let text = "[font]\nsize = 15\nstyle = 400\nweight = \"light\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.font.style.as_str(), config.font.size, config.font.weight), ("", 15.0, FontWeight::Light));
    assert!(left_out.len() == 1 && left_out[0].line == 3 && left_out[0].key.contains("style"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_with_no_face_between_the_weight_and_the_width_and_it_reads_back() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# style = ")).expect("the template names the key");
    assert_eq!(line, "# style = \"\"");
    assert_eq!(Config::parse(&format!("[font]\n{}\n", &line[2..])).unwrap().font.style, "");
    // MENDED to the new fact (his A1163d): the key before it in the template is `stroke_weight`, which took the place of `weight`, `thicken` and `thin`.
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# stroke_weight = ") < at("# style = ") && at("# style = ") < at("# cell_width = "));
    for line in TEMPLATE.lines().skip(at("# stroke_weight = ") + 1).take(at("# style = ") - at("# stroke_weight = ")) {
        assert!(line.chars().count() <= 80, "a line of the template is at most 80 wide: {line:?}");
    }
}

#[test]
fn a_choice_in_settings_writes_the_name_and_the_choice_of_the_weight_rows_words_takes_the_key_out_again() {
    assert_eq!(
        Pick::FontStyle("Light Italic".to_string()).changes(),
        [Change::Set { table: "font", key: "style", value: Setting::Text("Light Italic".to_string()) }]
    );
    assert_eq!(Pick::FontStyle(String::new()).changes(), [Change::Unset { table: "font", key: "style" }]);
    let own = "# mine\n[font]\nsize = 14 # points\nweight = \"light\"\n";
    let chosen = apply(own, &Pick::FontStyle("Bold Italic".to_string()).changes()).unwrap();
    let font = Config::parse(&chosen).unwrap().font;
    assert_eq!((font.style.as_str(), font.size, font.weight), ("Bold Italic", 14.0, FontWeight::Light), "{chosen}");
    assert!(chosen.contains("# mine") && chosen.contains("# points"), "what someone wrote of their own is still there: {chosen}");
    let back = apply(&chosen, &Pick::FontStyle(String::new()).changes()).unwrap();
    assert_eq!(Config::parse(&back).unwrap().font.style, "", "{back}");
    assert!(!back.contains("style"), "the key is gone from the file, not left empty: {back}");
}

#[test]
fn force_styles_is_off_until_the_file_turns_it_on_and_is_a_yes_or_a_no_on_its_own_line() {
    assert!(!Config::default().font.force_styles);
    assert!(!Config::parse("").unwrap().font.force_styles);
    assert!(!Config::parse("[font]\nthin = \"light\"\n").unwrap().font.force_styles, "another key of the table does not turn it on");
    for (said, on) in [("true", true), ("false", false)] {
        let config = Config::parse(&format!("[font]\nforce_styles = {said}\n")).unwrap();
        assert_eq!((config.font.force_styles, config.font.style.as_str()), (on, ""), "force_styles = {said}");
    }
    let text = "[font]\nsize = 15\nforce_styles = \"yes\"\nthin = \"light\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.font.force_styles, config.font.size), (false, 15.0), "a word costs that key, and it has its default");
    assert!(left_out.len() == 1 && left_out[0].line == 3 && left_out[0].key.contains("force_styles"), "{left_out:?}");
}

// MENDED to the new fact (his A1163d, "the same thing twice"): the template names `stroke_weight` and `bold_italic`, which say what `weight`, `thicken`, `thin` and `force_styles` said, and tells those four in a comment
// (they are read as they always were and never written again); a press of the word of the faces writes the one key and takes the older switch out.
#[test]
fn the_template_names_the_two_words_that_stand_for_the_older_four_and_a_pick_writes_only_its_key_and_takes_the_older_out() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# stroke_weight = ")).expect("the template names the key");
    assert_eq!(line, "# stroke_weight = \"normal\"");
    assert_eq!(Config::parse(&format!("[font]\n{}\n", &line[2..])).unwrap().font.stroke_weight, Some(crate::config::StrokeWeight::Normal));
    for older in ["# force_styles = ", "# thin = ", "# thicken = ", "# weight = "] {
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(older)), "the template no longer has a line that names {older}");
    }
    for older in ["force_styles", "thicken", "thin"] {
        assert!(TEMPLATE.lines().any(|line| line.starts_with('#') && line.contains(older)), "the template still tells {older} in a comment");
    }
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# stroke_weight = ") < at("# bold_italic = ") && at("# bold_italic = ") < at("# code_family = "));
    assert_eq!(
        Pick::FontBoldItalic(BoldItalic::Drawn).changes(),
        [Change::Set { table: "font", key: "bold_italic", value: Setting::Text("drawn".into()) }, Change::Unset { table: "font", key: "force_styles" }]
    );
    let own = "# mine\n[font]\nsize = 14 # points\nstyle = \"Light\"\nforce_styles = true\n";
    let chosen = apply(own, &Pick::FontBoldItalic(BoldItalic::Drawn).changes()).unwrap();
    let font = Config::parse(&chosen).unwrap().font;
    assert_eq!((font.bold_italic, font.force_styles, font.style.as_str(), font.size), (BoldItalic::Drawn, false, "Light", 14.0), "{chosen}");
    assert!(chosen.contains("# mine") && chosen.contains("# points") && !chosen.contains("force_styles"), "{chosen}");
}
