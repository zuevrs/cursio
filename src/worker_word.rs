//! The word a person reads for an agent that a Manager starts through Cursio: `worker`. It was `helper`, which read strangely, and `subagent` is only for the agent's OWN
//! sub-agents, the ones its program starts inside its own work (Claude Code's `Task`, Cursor's): it never names these.
//!
//! The word is kept here, in both languages, and what Rust puts together at run time asks for it: the count of them (`3 workers`) and the label before their names
//! (`Workers: Ada, Bo`). Another word is a change of the four forms in `word`. A sentence that is a key of the table of words (`i18n/ru.tsv`) is written out in full with the
//! word in it, because the table is read by the English text of the whole sentence and a hole could not take the Russian endings of a case.

use crate::i18n::{self, Lang};

/// The noun in one language: the form of one, of 2 to 4 (Russian) and of the rest, and the plural that a label takes.
struct Word {
    one: &'static str,
    few: &'static str,
    many: &'static str,
    plural: &'static str,
}

/// The four forms of the noun: the place that says what the word is.
fn word(lang: Lang) -> Word {
    match lang {
        Lang::En => Word { one: "worker", few: "workers", many: "workers", plural: "workers" },
        Lang::Ru => Word { one: "воркер", few: "воркера", many: "воркеров", plural: "воркеры" },
    }
}

/// The count and the noun in the form that the language gives that count: `1 worker`, `3 workers`.
pub(crate) fn counted(n: u64) -> String {
    counted_in(i18n::lang(), n)
}

/// The same count in English whatever the window speaks, for the words that Cursio writes for an agent to read (a tool's answer) and not for the person.
pub(crate) fn counted_english(n: u64) -> String {
    counted_in(Lang::En, n)
}

fn counted_in(lang: Lang, n: u64) -> String {
    let word = word(lang);
    let noun = [word.one, word.few, word.many][i18n::form(lang, n)];
    format!("{n} {noun}")
}

/// The word that stands before the name of one worker, or the names of several, with its capital: `Worker`, `Workers` (the label of `Worker: Ada`).
pub(crate) fn label(several: bool) -> String {
    label_in(i18n::lang(), several)
}

fn label_in(lang: Lang, several: bool) -> String {
    let word = word(lang);
    let text = if several { word.plural } else { word.one };
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_takes_the_noun_in_the_form_its_language_gives_it() {
        let english: Vec<String> = [0, 1, 2, 5, 11, 21].iter().map(|n| counted_in(Lang::En, *n)).collect();
        assert_eq!(english, ["0 workers", "1 worker", "2 workers", "5 workers", "11 workers", "21 workers"]);
        let russian: Vec<String> = [0, 1, 2, 4, 5, 11, 12, 21, 22, 25].iter().map(|n| counted_in(Lang::Ru, *n)).collect();
        assert_eq!(
            russian,
            ["0 воркеров", "1 воркер", "2 воркера", "4 воркера", "5 воркеров", "11 воркеров", "12 воркеров", "21 воркер", "22 воркера", "25 воркеров"]
        );
    }

    #[test]
    fn the_label_is_the_word_with_its_capital_for_one_and_for_several() {
        assert_eq!((label_in(Lang::En, false), label_in(Lang::En, true)), ("Worker".to_string(), "Workers".to_string()));
        assert_eq!((label_in(Lang::Ru, false), label_in(Lang::Ru, true)), ("Воркер".to_string(), "Воркеры".to_string()));
    }

    /// The words that came out are the ones of `word` and no retired one: the places that ask for the count and the label say `worker` and never `helper` or `subagent`.
    #[test]
    fn what_comes_out_of_the_one_function_says_worker_and_no_older_word() {
        for lang in [Lang::En, Lang::Ru] {
            for said in [counted_in(lang, 1), counted_in(lang, 3), label_in(lang, false), label_in(lang, true)] {
                let lower = said.to_lowercase();
                assert!(!lower.contains("helper") && !lower.contains("subagent") && !lower.contains("помощник"), "{said}");
            }
        }
        assert_eq!(counted(3), "3 workers", "a test speaks English whatever the system says");
        assert_eq!(label(true), "Workers");
    }

    /// The window's words follow the language, the words for an agent to read do not: what a tool answers is English for the agent whatever the person speaks.
    #[test]
    fn the_window_speaks_the_language_and_what_is_written_for_an_agent_stays_english() {
        let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
        assert_eq!((counted(1), counted(3), counted(5), label(false), label(true)), ("1 воркер".into(), "3 воркера".into(), "5 воркеров".into(), "Воркер".into(), "Воркеры".into()));
        assert_eq!((counted_english(1), counted_english(3)), ("1 worker".to_string(), "3 workers".to_string()));
    }
}
