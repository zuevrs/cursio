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
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("slash name", "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YY--", &deviations, in_a_command_name);
}

#[test]
fn the_slash_menu_finds_a_command_by_what_is_said_of_it_folded_as_a_whole() {
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("slash about", "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YY--", &deviations, in_what_a_command_says);
}

#[test]
fn a_symbol_is_found_by_its_name_folded_as_a_whole() {
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("at symbol", "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YY--", &deviations, in_a_symbol_name);
}

#[test]
fn a_file_of_a_mention_is_found_by_its_path_folded_as_a_whole() {
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
    ];
    pairs::run("at file", "YYY--Y--YYY-Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYYYYYYYY", &deviations, in_a_file_of_a_mention);
}

#[test]
fn a_row_of_the_model_menu_is_found_by_its_words_folded_as_a_whole() {
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
    ];
    pairs::run("model menu row", "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YYYY", &deviations, in_a_row_of_the_model_menu);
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
