//! What the hint says of where a suggestion came from, in the language of the window (`i18n_other_c`, his A1033): how many times a command was run in the folder is a counted noun, so
//! it takes the form its number asks for in Russian (`2 раза`, `5 раз`), and English says it as it always did. With Russian forced the test reads the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn how_many_times_a_command_was_run_in_the_folder_takes_the_form_its_number_asks_for() {
    let from_folder = |times| origin(&Why::Folder { times });
    assert_eq!(i18n::lang(), Lang::En);
    for (times, said) in [(1, "From this folder, once"), (2, "From this folder, 2 times"), (21, "From this folder, 21 times")] {
        assert_eq!(from_folder(times), said);
    }
    assert_eq!(origin(&Why::History), "From your history");

    let _speaking = i18n::forced::speak(Lang::Ru);
    // The three forms of the row: one (21), two to four (22), and the rest with eleven to fourteen.
    for (times, said) in [
        (2, "Из этой папки: 2 раза"),
        (4, "Из этой папки: 4 раза"),
        (5, "Из этой папки: 5 раз"),
        (11, "Из этой папки: 11 раз"),
        (21, "Из этой папки: 21 раз"),
        (22, "Из этой папки: 22 раза"),
        (25, "Из этой папки: 25 раз"),
    ] {
        assert_eq!(from_folder(times), said);
    }
    // Mended to the new fact: `once` and the history have their rows now, written with the colon of the counted ones.
    assert_eq!(from_folder(1), "Из этой папки: один раз");
    assert_eq!(origin(&Why::History), "Из вашей истории");
}
