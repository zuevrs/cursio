//! The count of the agents that the list of the registry shows, in the language of the window: a counted noun takes the form that its count asks for (`{n} agent`
//! has the four columns of a counted noun in `i18n/ru.tsv`), and English has its two.

use super::*;
use crate::i18n::Lang;

#[test]
fn a_counted_noun_takes_the_form_of_its_count_in_each_language() {
    assert_eq!([agents_count(0), agents_count(1), agents_count(2)], ["0 agents", "1 agent", "2 agents"]);

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (count, said) in [(0, "0 агентов"), (1, "1 агент"), (2, "2 агента"), (5, "5 агентов"), (11, "11 агентов"), (21, "21 агент"), (24, "24 агента")] {
        assert_eq!(agents_count(count), said);
    }
}
