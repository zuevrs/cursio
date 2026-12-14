//! The words of the families in the language of the window (`i18n_rail_a`): a counted noun takes the form its count has, a sentence with a hole has the
//! name put in by the sentence of the table, and a text that a `const` keeps is asked for where it is used. With Russian forced the tests read the real
//! `i18n/ru.tsv`, so the rows they name are the ones that are in it; a text that has no row is English still.

use super::*;
use crate::chat::Cost as Said;
use crate::i18n::Lang;

/// What an agent says its session cost, in dollars.
fn usd(amount: f64) -> Option<Said> {
    Some(Said { amount, currency: "USD".into() })
}

/// A manager (pane 1) and the helper (pane 2) that it began, each by its name and by what it said it cost.
fn manager_and_helper(lead: Option<Said>, build: Option<Said>) -> Cost {
    let agents = [(1, "lead", lead), (2, "build", build)];
    cost_under(&[1], &[(1, None), (2, Some(1))], |pane| {
        agents.iter().find(|agent| agent.0 == pane).map(|(_, name, said)| (name.to_string(), said.clone()))
    })
}

#[test]
fn a_counted_noun_of_a_family_takes_the_form_of_its_count_in_each_language() {
    // English has the two forms it always had: one, and the rest (0 too).
    assert_eq!([chat_words(1), chat_words(2), chat_words(0)], ["1 worker started", "2 workers started", "0 workers started"]);
    assert_eq!(closed_words(1), "Closed 1 worker. Bring them back on the Board.");
    assert_eq!(closed_words(4), "Closed 4 workers. Bring them back on the Board.");
    assert_eq!([end_words(0), end_words(1), end_words(3)], ["End this", "End this and the worker it started", "End this and the 3 workers it started"]);

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (count, words) in [
        (1, "Запущен 1 воркер"),
        (2, "Запущено 2 воркера"),
        (4, "Запущено 4 воркера"),
        (5, "Запущено 5 воркеров"),
        (11, "Запущено 11 воркеров"),
        (21, "Запущен 21 воркер"),
        (22, "Запущено 22 воркера"),
        (25, "Запущено 25 воркеров"),
    ] {
        assert_eq!(chat_words(count), words);
    }
    // These two nouns had no row when this was written and were English still: mended to the new fact, which is the rows that the Russian words of the window brought.
    // The second says no number in its forms, as the English of its key has no hole to put one in.
    for (count, words) in [(1, "Закрыт 1 воркер. Вернуть его можно на Доске."), (4, "Закрыто 4 воркера. Вернуть их можно на Доске."), (5, "Закрыто 5 воркеров. Вернуть их можно на Доске."), (21, "Закрыт 21 воркер. Вернуть его можно на Доске.")] {
        assert_eq!(closed_words(count), words);
    }
    assert_eq!(
        [end_words(0), end_words(1), end_words(3)],
        ["Завершить этого агента", "Завершить этого агента и запущенного им воркера", "Завершить этого агента и запущенных им воркеров"]
    );
}

#[test]
fn a_sentence_with_a_hole_has_its_name_put_in_by_the_sentence_of_the_table() {
    let told = manager_and_helper(usd(0.45), None);
    assert_eq!(via_words("builder"), "via builder");
    assert_eq!(told.words().as_deref(), Some("at least $0.45"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(via_words("builder"), "через builder");
    assert_eq!(told.words().as_deref(), Some("не меньше $0.45"));
    // A sum that every agent told is a sign and a number: it is said as it always was.
    assert_eq!(manager_and_helper(usd(0.45), usd(0.09)).words().as_deref(), Some("$0.54"));
}

#[test]
fn a_text_that_a_const_keeps_is_asked_for_where_it_is_used() {
    let cost = manager_and_helper(usd(0.45), usd(0.09));
    let (head, names) = cost.tip().expect("a family of two that tell has a tip");
    assert_eq!((head.as_str(), names.as_str()), ("Of the agents open now", "lead $0.45 \u{b7} build $0.09"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let (head, names) = cost.tip().expect("a family of two that tell has a tip");
    assert_eq!(head, "Среди открытых сейчас агентов");
    assert_eq!(names, "lead $0.45 \u{b7} build $0.09", "the names and the sums are what the agents said");
    // The key of the table is the text of the `const` as the code wrote it.
    assert_eq!(tr!(OPEN_NOW), "Среди открытых сейчас агентов");
}
