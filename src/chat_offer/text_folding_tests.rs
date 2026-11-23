//! What the offers of the `/` menu and of `@` do with the words of other alphabets. The commands and the skills (`slash`, and the rows of a
//! model's menu, `has_words`) make what was typed and each name small as a whole (`str::to_lowercase`: `İ` is `i` and a dot, a sigma that ends a
//! word is `ς`) and compare them as text: the name is what was typed, begins with it, has it, or what is said of it has it. The functions, the
//! symbols and the files that `@` offers are found the same way, or through the finder of files (`files::find`). There are no marks here.
use super::*;
use crate::chat::Command;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn command(name: &str, about: &str) -> Command {
    Command { name: name.into(), about: about.into(), hint: None }
}

fn in_a_command_name(pair: &Pair) -> Outcome {
    if slash(&[command(pair.text, "")], &[], pair.query, 10).len() == 1 { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

fn in_what_a_command_says(pair: &Pair) -> Outcome {
    if slash(&[command("zz", pair.text)], &[], pair.query, 10).len() == 1 { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

fn in_a_symbol_name(pair: &Pair) -> Outcome {
    let symbol = Symbol { name: pair.text.into(), kind: "fn", path: "q/q.q".into(), line: 1 };
    if symbols(&[symbol], pair.query, 10).len() == 1 { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

fn in_a_file_of_a_mention(pair: &Pair) -> Outcome {
    let index = vec![format!("docs/{}", pair.text)];
    if files(&index, pair.query, 10).len() == 1 { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

fn in_a_row_of_the_model_menu(pair: &Pair) -> Outcome {
    if has_words(pair.text, pair.query) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}


#[test]
fn the_slash_menu_finds_a_command_by_its_name_folded_as_a_whole() {
    // MENDED TO THE NEW FACT of b3689 (the letters that were typed, in the order they were typed, are a fifth rank of a name): a mark, a zero-width space or a bidi control that
    // sits among the letters of a name no longer keeps the word that was typed without it from finding the name, so `ru_stress_mark_in_text`, `bidi_override_in_the_middle` and
    // `zero_width_space_in_a_word` are found now, and the last, which the reader expects to be found, is no deviation any more.
    let deviations = [
        "flag_across_two_flags",
        "no_break_space_typed_as_space",
    ];
    pairs::run("slash name", "YYY--YYYYYYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYYYYYY--", &deviations, in_a_command_name);
}

#[test]
fn the_slash_menu_finds_a_command_by_what_is_said_of_it_folded_as_a_whole() {
    let deviations = [
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("slash about", "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--", &deviations, in_what_a_command_says);
}

#[test]
fn a_symbol_is_found_by_its_name_folded_as_a_whole() {
    let deviations = [
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("at symbol", "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--", &deviations, in_a_symbol_name);
}

#[test]
fn a_file_of_a_mention_is_found_by_its_path_folded_as_a_whole() {
    let deviations = [
        "flag_across_two_flags",
    ];
    pairs::run("at file", "YYY--YYYYYYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYYYYYYYY", &deviations, in_a_file_of_a_mention);
}

#[test]
fn a_row_of_the_model_menu_is_found_by_its_words_folded_as_a_whole() {
    let deviations = [
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
    ];
    pairs::run("model menu row", "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YYYY", &deviations, in_a_row_of_the_model_menu);
}

#[test]
fn ten_thousand_commands_and_files_are_looked_through_in_a_bounded_time() {
    let names = pairs::entries(10_000);
    let list: Vec<Command> = names.iter().map(|name| command(name, "")).collect();
    let paths: Vec<String> = names.iter().enumerate().map(|(n, name)| format!("src/{}/{name}", n % 40)).collect();
    pairs::within("slash and at", 8, || {
        for query in pairs::QUERIES {
            let offered = slash(&list, &[], query, 24);
            assert!(offered.len() <= 24, "{query:?}");
            let offered = files(&paths, query, 24);
            assert!(offered.len() <= 24, "{query:?}");
        }
    });
}

#[test]
fn a_letter_and_its_mark_apart_are_one_letter_in_every_offer_of_the_field() {
    pairs::spellings("slash name", in_a_command_name);
    pairs::spellings("slash about", in_what_a_command_says);
    pairs::spellings("at symbol", in_a_symbol_name);
    pairs::spellings("at file", in_a_file_of_a_mention);
    pairs::spellings("model menu row", in_a_row_of_the_model_menu);
}
