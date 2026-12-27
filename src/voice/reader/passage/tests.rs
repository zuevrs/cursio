use super::*;

fn said(reply: &str, from: usize) -> Vec<String> {
    Passage::of(reply, "").pieces_from(from).into_iter().map(|piece| piece.text).collect()
}

#[test]
fn paragraphs_are_read_in_the_order_they_stand() {
    let reply = "First paragraph says one thing.\n\nSecond paragraph says another.\n\nThird paragraph ends it.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.units().len(), 3);
    assert_eq!(said(reply, 0), ["First paragraph says one thing.", "Second paragraph says another.", "Third paragraph ends it."]);
    assert_eq!(said(reply, 1), ["Second paragraph says another.", "Third paragraph ends it."], "from a unit on, and nothing before it");
}

#[test]
fn the_lines_of_one_paragraph_are_one_unit() {
    let reply = "The build is green\nand the tests passed.\n\nNext.";
    assert_eq!(Passage::of(reply, "").units().len(), 2);
    assert_eq!(said(reply, 0), ["The build is green and the tests passed.", "Next."]);
}

#[test]
fn a_reply_in_russian_is_read_whole_and_tells_its_language() {
    let reply = "Сборка зелёная. Все тесты прошли.\n\n## Что дальше\n\n- Проверить настройки.\n- Закоммитить изменения.";
    let passage = Passage::of(reply, "ru-RU");
    let pieces = passage.pieces_from(0);
    let texts: Vec<&str> = pieces.iter().map(|piece| piece.text.as_str()).collect();
    assert_eq!(texts, ["Сборка зелёная. Все тесты прошли.", "Что дальше.", "Проверить настройки.", "Закоммитить изменения."]);
    assert!(pieces.iter().all(|piece| piece.language.starts_with("ru")), "{pieces:?}");
}

#[test]
fn a_list_is_read_in_its_own_order_without_its_marks() {
    let reply = "Steps:\n\n1. Open the file.\n2. Change the line.\n3. Save it.\n\nThat is all.";
    let passage = Passage::of(reply, "");
    let kinds: Vec<Kind> = passage.units().iter().map(|unit| unit.kind).collect();
    assert_eq!(kinds, [Kind::Words, Kind::Item, Kind::Item, Kind::Item, Kind::Words]);
    assert_eq!(said(reply, 1), ["Open the file.", "Change the line.", "Save it.", "That is all."], "every item is a piece of its own, in the order of the list");
    // Each item is a place to start from.
    assert_eq!(said(reply, 3), ["Save it.", "That is all."]);
}

#[test]
fn an_item_that_goes_on_over_lines_is_one_unit() {
    let reply = "- First item\n  goes on here.\n- Second item.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.units().len(), 2);
    assert_eq!(said(reply, 0), ["First item goes on here.", "Second item."]);
}

#[test]
fn code_is_not_read_but_a_short_word_of_code_in_a_sentence_is() {
    let reply = "Run `cargo test` first.\n\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n\nThen look at main.rs again.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.units().iter().map(|unit| unit.left).collect::<Vec<_>>(), [None, Some(Left::Code), None]);
    assert_eq!(said(reply, 0), ["Run cargo test first.", "Then look at main.rs again."]);
    assert!(passage.left_out().code);
    assert!(!passage.left_out().table && !passage.left_out().log);
}

#[test]
fn tables_and_the_output_of_programs_are_left_out_and_say_so() {
    let reply = "Results:\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n2026-12-16T07:01:02 INFO started\n[ERROR] failed to connect\n\nDone.";
    let passage = Passage::of(reply, "");
    assert_eq!(said(reply, 0), ["Results:", "Done."]);
    assert!(passage.left_out().table && passage.left_out().log);
    assert_eq!(passage.units().iter().map(|unit| unit.left).collect::<Vec<_>>(), [None, Some(Left::Table), Some(Left::Log), None]);
}

#[test]
fn what_a_fold_or_a_thought_hides_is_not_read() {
    let reply = "Before.\n\n<think>I should check the config first.\nMaybe it is wrong.</think>\n\n<details>\n<summary>Full log</summary>\n\nline one\nline two\n</details>\n\nAfter.";
    let passage = Passage::of(reply, "");
    assert_eq!(said(reply, 0), ["Before.", "Full log.", "After."], "the summary of a shut fold is on the screen and is read as a heading");
    assert!(passage.left_out().hidden);
    assert!(!said(reply, 0).iter().any(|text| text.contains("config") || text.contains("line one")));
}

#[test]
fn a_fold_that_is_open_is_read_whole() {
    let reply = "<details open>\n<summary>More</summary>\n\nInside the fold.\n</details>";
    assert_eq!(said(reply, 0), ["More.", "Inside the fold."]);
    assert!(!Passage::of(reply, "").left_out().hidden);
}

#[test]
fn a_fold_on_one_line_hides_its_body_and_keeps_its_summary() {
    let reply = "<details><summary>Why</summary>Because.</details>\n\nNext sentence here.";
    assert_eq!(said(reply, 0), ["Why.", "Next sentence here."]);
}

#[test]
fn marks_of_markdown_and_links_are_not_spoken() {
    let reply = "See **the docs** at [the guide](https://example.com/guide) and https://example.com/x for more.\n\n> A quoted line.\n\n![chart](c.png)";
    assert_eq!(said(reply, 0), ["See the docs at the guide and for more.", "A quoted line."]);
}

#[test]
fn a_reply_that_is_only_code_has_nothing_to_read() {
    let reply = "```\nlet a = 1;\n```";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.readable_from(0), None);
    assert!(passage.pieces_from(0).is_empty());
    assert!(Passage::of("", "").pieces_from(0).is_empty());
    assert!(Passage::of("   \n\n  ", "").units().is_empty());
}

#[test]
fn reading_from_a_unit_that_is_not_read_starts_at_the_next_one_that_is() {
    let reply = "Intro line here.\n\n```\ncode\n```\n\nAfter the code.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.readable_from(1), Some(2));
    assert_eq!(passage.readable_from(0), Some(0));
    assert_eq!(passage.readable_from(3), None);
    assert_eq!(said(reply, 1), ["After the code."]);
}

#[test]
fn sentences_are_cut_where_a_sentence_ends_and_not_at_an_abbreviation_a_number_or_a_file() {
    let reply = "Dr. Smith ran version 3.14 of main.rs, e.g. the new one. It was fast! Was it right? Yes... It was.";
    // A sentence of a few words is said with the one after it, so `It was fast!` and `Was it right?` are one piece.
    assert_eq!(said(reply, 0), ["Dr. Smith ran version 3.14 of main.rs, e.g. the new one.", "It was fast! Was it right?", "Yes... It was."]);
}

#[test]
fn a_very_long_sentence_is_cut_at_a_comma_and_every_piece_is_short() {
    let clause = "the build step takes the files that changed";
    let reply = format!("First {}, and then {}.", vec![clause; 8].join(", "), vec![clause; 8].join(", "));
    let pieces = said(&reply, 0);
    assert!(pieces.len() > 1, "{pieces:?}");
    assert!(pieces.iter().all(|piece| piece.chars().count() <= PIECE_MOST), "{pieces:?}");
    assert_eq!(pieces.join(" ").split_whitespace().collect::<Vec<_>>(), reply.split_whitespace().collect::<Vec<_>>(), "nothing is lost in the cut");
}

#[test]
fn a_run_of_letters_with_no_space_is_cut_without_splitting_a_letter() {
    let long = "я".repeat(300);
    let reply = format!("Старт {long} конец.");
    for piece in said(&reply, 0) {
        assert!(piece.chars().count() <= PIECE_MOST + 1, "{}", piece.chars().count());
    }
}

#[test]
fn the_same_reply_is_cut_the_same_way_every_time() {
    let reply = "One.\n\n- two\n- three\n\n```\nx\n```\n\nFour five six seven.";
    assert_eq!(Passage::of(reply, "ru-RU"), Passage::of(reply, "ru-RU"));
}

#[test]
fn a_selection_is_found_by_its_first_words_in_the_paragraph_it_begins_in() {
    let reply = "Alpha says the first thing clearly.\n\nBeta says something quite different here.\n\nGamma ends the reply politely.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.locate("something quite different", None), Some(1));
    assert_eq!(passage.locate("Gamma ends the reply politely.", None), Some(2));
    assert_eq!(passage.locate("Alpha says the first thing clearly.\nBeta says something", None), Some(0), "a selection that runs on is judged by where it begins");
    assert_eq!(passage.locate("Words that stand in no paragraph of this reply", None), None);
}

#[test]
fn a_selection_of_a_list_item_begins_in_that_item_with_or_without_its_mark() {
    let reply = "Steps:\n\n1. Open the file.\n2. Change the line.\n3. Save it.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.locate("Change the line.", None), Some(2));
    assert_eq!(passage.locate("2. Change the line.", None), Some(2));
    assert_eq!(passage.locate("\u{2022} Save it.", None), Some(3));
}

#[test]
fn a_selection_in_a_block_of_code_begins_in_that_block() {
    let reply = "Look at this.\n\n```\nlet total = add(first, second);\n```\n\nThat is the call.";
    let passage = Passage::of(reply, "");
    let at = passage.locate("let total = add(first, second);", None).expect("found");
    assert_eq!(passage.units()[at].left, Some(Left::Code));
    assert_eq!(passage.readable_from(at), Some(2), "the reading starts at the words after it");
}

#[test]
fn a_word_that_is_in_many_paragraphs_is_told_apart_by_where_the_pointer_was() {
    let reply = "The cache is warm.\n\nThe cache is cold.\n\nThe cache is gone.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.locate("cache", Some(0.05)), Some(0));
    assert_eq!(passage.locate("cache", Some(0.5)), Some(1));
    assert_eq!(passage.locate("cache", Some(0.95)), Some(2));
    assert_eq!(passage.locate("cache", None), Some(0), "with no place to go by, the first");
}

#[test]
fn a_selection_that_fits_the_end_of_one_paragraph_is_taken_over_another_that_only_has_its_words() {
    let reply = "Alpha ends with the same words as beta.\n\nThe same words as beta are in the middle of this one, then it goes on.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.locate("the same words as beta.", None), Some(0), "its end is the end of the paragraph");
}

#[test]
fn a_selection_is_looked_for_in_cyrillic_too() {
    let reply = "Первый абзац рассказывает о сборке.\n\nВторой абзац говорит о тестах и проверках.";
    let passage = Passage::of(reply, "ru-RU");
    assert_eq!(passage.locate("о тестах и проверках", None), Some(1));
    assert_eq!(passage.locate("ПЕРВЫЙ абзац", None), Some(0));
}

#[test]
fn a_place_a_fraction_of_the_way_down_is_a_unit() {
    let reply = "aaaa bbbb.\n\ncccc dddd.\n\neeee ffff.";
    let passage = Passage::of(reply, "");
    assert_eq!(passage.unit_at(0.0), Some(0));
    assert_eq!(passage.unit_at(0.5), Some(1));
    assert_eq!(passage.unit_at(1.0), Some(2));
    assert_eq!(Passage::of("", "").unit_at(0.5), None);
}

#[test]
fn a_replayed_reply_keeps_both_selection_positions_but_reads_to_one_boundary() {
    let reply = "Сначала проверяем входные данные.\n\nThen compare the output.";
    let replay = format!("{reply}\n\n{reply}");
    let once = said(reply, 0);
    assert_eq!(said(&replay, 0), once);
    assert_eq!(said(&replay, 1), once[1..]);
    assert_eq!(said(&replay, 2), once);
    assert_eq!(said(&replay, 3), once[1..]);
    let repeated = format!("{replay}\n\n{reply}");
    assert_eq!(said(&repeated, 0), once);
    assert_eq!(said(&repeated, 3), once[1..]);
    assert_eq!(said("A single line.\nA single line.", 0), said("A single line.", 0));
    let changed = format!("{reply}\n\n{reply} More follows.");
    assert_eq!(said(&changed, 0), [once.clone(), said(&format!("{reply} More follows."), 0)].concat());
}

#[test]
fn adjacent_sentences_without_spaces_keep_voice_boundaries_and_selection() {
    let source = "A separate introduction.\n\n完了しました。다음 단계를 시작합니다！続けますか？";
    let passage = Passage::of(source, "en-GB");
    let unit = passage.locate("다음 단계를 시작합니다", None).unwrap();
    let pieces = passage.pieces_from(unit);
    assert_eq!(pieces.iter().map(|piece| piece.language.as_str()).collect::<Vec<_>>(), ["ja", "ko", "ja"]);
    assert!(pieces.iter().all(|piece| piece.unit == unit));
    assert_eq!(pieces.iter().map(|piece| piece.text.as_str()).collect::<String>(), source.lines().last().unwrap());
}
