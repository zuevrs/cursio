//! What the search of the model menu looks in: the NAME of a row, its PROVIDER and its ROUTE, and how a word that joins them is read (`matches`, `route_of`). The rows have the shapes that real
//! agents give them (omp's and OpenCode's `provider/id`, a router's group, dsh's JSON pair), and the lists that the window makes of what they said are in `real_lists_tests`. Logic only: no window.
use super::*;
use crate::testkit::text_folding_pairs as pairs;
use chat_options::{ModelControl, ModelRow};

pub(super) fn row(value: &str, title: &str, group: &str) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: group.into(), current: false }
}

/// A control with the rows and nothing else, as `plan` reads it.
pub(super) fn control(rows: Vec<ModelRow>) -> ModelControl {
    ModelControl {
        id: "model".into(),
        chip: String::new(),
        level: None,
        mark: String::new(),
        searchable: true,
        rows,
        levels_id: None,
        levels_title: "Thinking".into(),
        levels: Vec::new(),
        levels_note: None,
        fast: None,
        context: None,
        forced: None,
        ran: None,
        recommended: Vec::new(),
        efforts: Vec::new(),
    }
}

/// The places of the rows that `query` leaves, in the order the agent has them.
fn which(rows: &[ModelRow], query: &str) -> Vec<usize> {
    let words = words_of(query);
    (0..rows.len()).filter(|&at| matches(&rows[at], &words)).collect()
}

/// The titles of the rows that `query` leaves, in the order the agent has them.
fn found(rows: &[ModelRow], query: &str) -> Vec<String> {
    which(rows, query).into_iter().map(|at| rows[at].title.clone()).collect()
}

/// Models of three providers, one of them reached through a router that has a group of its own, as omp and OpenCode list them.
pub(super) fn catalogue() -> Vec<ModelRow> {
    vec![
        row("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", ""),
        row("openrouter/anthropic/claude-sonnet-4", "Claude Sonnet 4", "OpenRouter"),
        row("openai/gpt-5.2", "GPT-5.2", "OpenAI"),
        row("deepseek/deepseek-reasoner", "DeepSeek R1", "DeepSeek"),
    ]
}

#[test]
fn a_word_is_found_in_the_name_the_provider_or_the_route_and_every_word_must_be() {
    let rows = catalogue();
    assert_eq!(found(&rows, "sonnet"), ["Claude Sonnet 4.5", "Claude Sonnet 4"], "the name");
    assert_eq!(found(&rows, "openrouter"), ["Claude Sonnet 4"], "the provider: the group the agent lists the row under");
    assert_eq!(found(&rows, "reasoner"), ["DeepSeek R1"], "the route: what the agent knows the row by, which its name does not say");
    assert_eq!(found(&rows, "anthropic"), ["Claude Sonnet 4.5", "Claude Sonnet 4"], "a provider that only the route says, in two rows");
    assert_eq!(found(&rows, "sonnet openrouter"), ["Claude Sonnet 4"], "a word of the name and a word of the provider");
    assert_eq!(found(&rows, "4.5 anthropic"), ["Claude Sonnet 4.5"], "a word of the name and a word of the route");
    assert_eq!(found(&rows, "openrouter 4.5"), Vec::<String>::new(), "every word is asked for");
    assert_eq!(found(&rows, "SONNET"), found(&rows, "sonnet"), "the case does not matter");
    assert_eq!(found(&rows, "").len(), rows.len(), "no word, every row");
    assert_eq!(found(&rows, "  \t ").len(), rows.len(), "nothing but spaces, every row");
}

#[test]
fn a_word_that_joins_a_provider_and_a_model_is_read_as_its_pieces() {
    let rows = catalogue();
    assert_eq!(found(&rows, "anthropic/sonnet"), ["Claude Sonnet 4.5", "Claude Sonnet 4"], "the route and the name");
    assert_eq!(found(&rows, "openrouter/sonnet"), ["Claude Sonnet 4"], "the provider and the name");
    assert_eq!(found(&rows, "sonnet/anthropic"), found(&rows, "anthropic/sonnet"), "the pieces are not asked for in an order");
    assert_eq!(found(&rows, "openai:gpt"), ["GPT-5.2"], "a colon joins as a slash does");
    assert_eq!(found(&rows, "gpt@openai"), ["GPT-5.2"], "so does an at");
    assert_eq!(found(&rows, "deepseek,r1"), ["DeepSeek R1"], "and a comma");
    assert_eq!(found(&rows, "openai\\gpt"), ["GPT-5.2"], "and a backslash");
    assert_eq!(found(&rows, "anthropic/gpt"), Vec::<String>::new(), "every piece is asked for");
    // The id as the agent has it, typed whole, finds its own row and not the row of the router that only ends alike.
    assert_eq!(found(&rows, "anthropic/claude-sonnet-4-5"), ["Claude Sonnet 4.5"]);
    assert_eq!(found(&rows, "openai/"), ["GPT-5.2"], "a join at the end, where the typing is not done");
    assert_eq!(found(&rows, "anthropic/ sonnet"), ["Claude Sonnet 4.5", "Claude Sonnet 4"], "and with a space after it the words are two");
}

#[test]
fn a_word_of_nothing_but_joins_is_no_piece_and_finds_nothing_and_a_long_one_is_cut() {
    let rows = catalogue();
    for word in ["//", ":/@", ",,,", "\\/"] {
        assert_eq!(found(&rows, word), Vec::<String>::new(), "{word:?} has no piece to find, and no piece is not every piece");
    }
    let letters = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
    let one = [row("", "a b c d e f g h i j", "")];
    let joined = |count: usize| letters[..count].join("/");
    assert_eq!(found(&one, &joined(MOST_PIECES)).len(), 1, "a word of the most pieces is read as them");
    assert_eq!(found(&one, &joined(MOST_PIECES + 1)).len(), 0, "a word of more is no id of a model, and is not looked for piece by piece");
}

/// The six models that dsh's router listed, as the window read them: ONE group, a value that is JSON text of the provider and the model, and three rows under one name.
fn dsh_pairs() -> Vec<ModelRow> {
    let list = [
        ("[\"deepseek-official\",\"deepseek-v4-flash\"]", "deepseek-v4-flash"),
        ("[\"deepseek-official\",\"deepseek\"]", "DeepSeek-V4.1-Flash (official API)"),
        ("[\"deepseek-official\",\"deepseek-flash\"]", "DeepSeek-V4.1-Flash (official API)"),
        ("[\"deepseek-official\",\"deepseek-official\"]", "DeepSeek-V4.1-Flash (official API)"),
        ("[\"deepseek-official\",\"glm-5.3\"]", "GLM-5.3 (z.ai)"),
        ("[\"deepseek-official\",\"glm-5.3-flash\"]", "GLM-5.3-Flash (z.ai)"),
    ];
    list.iter().map(|(value, title)| row(value, title, "DeepSeek")).collect()
}

#[test]
fn a_value_that_is_json_text_is_searched_as_its_words_and_never_as_the_text() {
    let rows = dsh_pairs();
    let one_name = "DeepSeek-V4.1-Flash (official API)";
    assert_eq!(found(&rows, "z.ai"), ["GLM-5.3 (z.ai)", "GLM-5.3-Flash (z.ai)"], "the name");
    assert_eq!(found(&rows, "deepseek-flash"), [one_name], "the model of the pair, which of the three rows of one name it is");
    assert_eq!(found(&rows, "deepseek-official/deepseek-flash"), [one_name], "the pair, joined as it is read");
    // What the row says under its name, `provider / model`, is what can be typed back.
    assert_eq!(found(&rows, "deepseek-official / deepseek-flash"), [one_name]);
    assert_eq!(found(&rows, "deepseek-official/glm"), ["GLM-5.3 (z.ai)", "GLM-5.3-Flash (z.ai)"], "the provider of the pair and a word of a name");
    // The marks of the text are no part of what the row says.
    for text in ["[\"deepseek-official\"", "\"", "[", "]", "\",\"", "{"] {
        assert_eq!(found(&rows, text), Vec::<String>::new(), "{text:?} is JSON, and no row says it");
    }
}

#[test]
fn json_that_is_not_a_pair_says_what_the_menu_says_of_it() {
    let rows = [
        row("[\"a\",\"b\",\"c\"]", "Same", ""),
        row("{\"model\":\"x\"}", "Same", ""),
        row("[1,2]", "Same", ""),
        row("[unclosed", "Same", ""),
    ];
    assert_eq!(found(&rows, "b").len(), 1, "an array of words is its words");
    assert_eq!(found(&rows, "a/b/c").len(), 1, "and they are joined as they are said");
    assert_eq!(found(&rows, "model").len(), 0, "an object says nothing to read");
    assert_eq!(found(&rows, "1").len(), 0, "nor do numbers");
    assert_eq!(found(&rows, "unclosed").len(), 1, "text that only looks like JSON is a plain value");
}

#[test]
fn an_address_or_a_key_in_a_value_is_never_searched_and_the_rest_of_the_row_still_is() {
    // A key built here, so that no text of one stands in the file: the shape of the keys that a service hands out.
    let key = format!("sk-{}", "x9".repeat(15));
    let rows = [
        row("https://me:hunter2@api.example.com/v1/gpt", "Gateway GPT", ""),
        row(&format!("acme/{key}"), "Acme Private", ""),
        row(&key, "Bare Key", ""),
        row("[\"acme\",\"https://host.example/v1\"]", "Pair Model", ""),
        row("llm-platform/claude@2025-05-14", "Claude Dated", ""),
    ];
    for word in ["hunter2", "example.com", "https", "host.example", "x9x9", "api.example.com/v1"] {
        assert_eq!(found(&rows, word), Vec::<String>::new(), "{word:?}: what the value holds that a row may not say is not found by");
    }
    assert_eq!(found(&rows, "gateway"), ["Gateway GPT"], "the name is the row's own and stays");
    assert_eq!(found(&rows, "acme"), ["Acme Private", "Pair Model"], "the provider of a pair stays where its model is left out");
    assert_eq!(found(&rows, "2025-05-14"), ["Claude Dated"], "an at is no sign of a secret: it is in the ids of dated models");
    assert_eq!(found(&rows, "claude@2025"), ["Claude Dated"]);
    assert_eq!(route_of(&rows[0].value), Route::default());
    assert_eq!(route_of(&rows[3].value), Route { provider: "acme".into(), id: String::new() });
}

#[test]
fn a_row_that_lacks_a_field_is_found_by_the_others_and_a_row_that_says_none_by_no_word() {
    let rows = [
        row("", "Orphan", ""),
        row("anthropic/x", "", ""),
        row("", "", "Anthropic"),
        row("   ", "Blank", " "),
        row("", "", ""),
    ];
    assert_eq!(which(&rows, "orphan"), [0], "no value, no group");
    assert_eq!(which(&rows, "anthropic"), [1, 2], "no name: the route finds the second and the group the third");
    assert_eq!(which(&rows, "x"), [1], "only the route has an x");
    assert_eq!(which(&rows, "blank"), [3], "a value of nothing but spaces is nothing");
    assert_eq!(which(&rows, "a"), [0, 1, 2, 3], "the row that says nothing is found by no word");
    assert_eq!(which(&rows, ""), [0, 1, 2, 3, 4], "and with no word every row is left, even this one");
}

#[test]
fn letters_of_other_alphabets_are_found_in_each_field_and_across_a_join() {
    let rows = [
        row("yandex/yagpt-5", "\u{42f}\u{43d}\u{434}\u{435}\u{43a}\u{441}GPT \u{41f}\u{440}\u{43e}", "\u{42f}\u{43d}\u{434}\u{435}\u{43a}\u{441}"),
        row("yoga/m", "\u{41c}\u{43e}\u{434}\u{435}\u{43b}\u{44c}", "\u{418}\u{306}\u{43e}\u{433}\u{430}"),
        row("tr/istanbul-1", "\u{130}stanbul Model", ""),
        row("gr/hodos", "Hodos", "\u{39f}\u{394}\u{39f}\u{3a3}"),
    ];
    // Capitals and small letters, in the name, the provider and the route, and a join between two alphabets.
    assert_eq!(found(&rows, "\u{42f}\u{41d}\u{414}\u{415}\u{41a}\u{421}").len(), 1);
    assert_eq!(found(&rows, "\u{44f}\u{43d}\u{434}\u{435}\u{43a}\u{441}/\u{43f}\u{440}\u{43e}").len(), 1, "provider and name, in Cyrillic");
    assert_eq!(found(&rows, "yandex/\u{43f}\u{440}\u{43e}").len(), 1, "the route in Latin letters and the name in Cyrillic");
    // The short i with its breve, written as one letter and as a letter and a mark, in the provider and in the word typed: the same letter.
    assert_eq!(found(&rows, "\u{439}\u{43e}\u{433}\u{430}").len(), 1);
    assert_eq!(found(&rows, "\u{438}\u{306}\u{43e}\u{433}\u{430}/\u{43c}\u{43e}\u{434}\u{435}\u{43b}\u{44c}").len(), 1, "and across a join, with the mark apart");
    // The dotted capital of Turkish is the `i` of whoever types `istanbul`, and a sigma at the end of a word is the one of the middle.
    assert_eq!(found(&rows, "istanbul/model").len(), 1);
    assert_eq!(found(&rows, "\u{130}STANBUL").len(), 1);
    assert_eq!(found(&rows, "\u{3bf}\u{3b4}\u{3bf}\u{3c2}").len(), 1, "the group in capitals, found by its small letters");
    assert_eq!(found(&rows, "\u{39f}\u{394}\u{39f}\u{3a3}/HODOS").len(), 1, "and typed in capitals, with the sigma before a join");
}

#[test]
fn the_route_of_a_value_is_read_as_the_menu_reads_it_under_the_name() {
    let said = |value: &str| route_of(value).text();
    assert_eq!(said("openai/gpt-5"), "openai/gpt-5", "a value that is not JSON text is said as it is, provider and all");
    assert_eq!(said("  openai/gpt-5 \n"), "openai/gpt-5", "without the spaces around it");
    assert_eq!(said("[\"openai\",\"gpt-5\"]"), "openai / gpt-5", "a pair is its provider and its model");
    assert_eq!(said("[\"\",\"gpt-5\"]"), "gpt-5", "a part that is empty is not said");
    assert_eq!(said("[\"a\",\"b\",\"c\"]"), "a / b / c", "an array of other words is those words");
    assert_eq!(said("[\"\",\" \"]"), "");
    assert_eq!(said("{\"model\":\"x\"}"), "", "any other JSON says nothing");
    assert_eq!(said("[1,2]"), "");
    assert_eq!(said("[[\"a\"]]"), "");
    assert_eq!(said("[unclosed"), "[unclosed", "text that only looks like JSON is a plain value");
    assert_eq!(said(""), "");
    let pair = route_of("[\"openai\",\"gpt-5\"]");
    assert_eq!((pair.provider.as_str(), pair.id.as_str()), ("openai", "gpt-5"));
    let plain = route_of("openai/gpt-5");
    assert!(plain.provider.is_empty(), "the provider is not guessed from the front of an id");
}

#[test]
fn ten_thousand_models_are_searched_by_their_routes_and_by_mixed_words_in_a_bounded_time() {
    // The names are the hard ones of the table (other alphabets, a dotted capital, a family of emoji); the values are of the four kinds that agents give.
    let rows: Vec<ModelRow> = pairs::entries(10_000)
        .iter()
        .enumerate()
        .map(|(at, title)| {
            let value = match at % 4 {
                0 => format!("provider{}/model-{at}", at % 50),
                1 => format!("[\"provider{}\",\"model-{at}\"]", at % 50),
                2 => format!("[\"a\",\"b\",\"c-{at}\"]"),
                _ => format!("https://host{at}.example/v1/model"),
            };
            row(&value, title, &format!("Group {}", at % 7))
        })
        .collect();
    let mixed = ["provider1/model-1", "provider7:main", "a/b/c/d/e/f/g/h/i/j/k", "//////////", "////x", "main/\u{436}\u{438}\u{440}\u{430}\u{444}", "model-9999 provider49", "@@@@@@@@@@@@@@@@"];
    let words = words_of("provider1/model-1");
    assert!(rows.iter().any(|one| matches(one, &words)), "the pair `provider1`, `model-1` is found by its pieces");
    pairs::within("model menu list by route", 8, || {
        for query in &mixed {
            let words = words_of(query);
            let kept = rows.iter().filter(|one| matches(one, &words)).count();
            assert!(kept <= rows.len(), "{query:?}");
        }
    });
}
