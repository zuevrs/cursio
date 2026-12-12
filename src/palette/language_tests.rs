//! The palette and the one search in the language of the window (`build302`): a row is shown in the words of the window and keeps the English
//! text of its code as its key, a person who types English words finds a row that a Russian window shows in Russian, and what scripts, the
//! config, the recents and the shell know a row by does not follow the language. With Russian forced the tests read the real `i18n/ru.tsv`,
//! so the rows they name are the ones that are in it (`Text size: bigger` and `Text size: smaller` with their lists of words, `Connect to {name}`, `Switch to {name}` and counted nouns).

use super::*;
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};

const BIGGER: &str = "cmd:Text size: bigger";
const SMALLER: &str = "cmd:Text size: smaller";

/// The rows the ranker is given: three commands that the table has words for, the first two with a word in common in their English lists (`zoom`)
/// and in their Russian ones.
fn rows() -> Vec<Entry> {
    [Command::Bigger, Command::Smaller, Command::NewTab].into_iter().map(Entry::command).collect()
}

/// The keys of the rows that a query finds, best first.
fn found(rows: &[Entry], query: &str) -> Vec<String> {
    rank(rows, query).iter().map(|hit| rows[hit.entry].choice.key().expect("a command has a key")).collect()
}

fn sorted(mut keys: Vec<String>) -> Vec<String> {
    keys.sort();
    keys
}

#[test]
fn with_english_a_row_is_what_its_code_wrote_and_nothing_is_added_to_find_it_by() {
    assert_eq!(i18n::lang(), Lang::En);
    let bigger = Entry::command(Command::Bigger);
    assert_eq!(bigger.title, "Text size: bigger");
    assert_eq!(bigger.keywords, "zoom in font larger increase", "the list as it is written, and not once more after itself");
    assert_eq!(english_title(&bigger), "", "the shown title is the English one: no second title is held up to the query");
    assert_eq!(found_by("zoom in font larger increase"), "zoom in font larger increase");

    let rows = rows();
    assert_eq!(found(&rows, "bigger text")[0], BIGGER);
    assert_eq!(found(&rows, "larger"), [BIGGER]);
    assert_eq!(sorted(found(&rows, "zoom")), [BIGGER, SMALLER]);
    assert!(found(&rows, "увеличить").is_empty(), "the Russian words find nothing where nothing is Russian");
}

#[test]
fn with_russian_a_row_shows_the_words_of_its_row_and_keeps_its_english_title_as_the_key() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let bigger = Entry::command(Command::Bigger);
    assert_eq!(bigger.title, "Увеличить текст");
    assert_eq!(Command::Bigger.title(), "Text size: bigger", "the title of the code is the key: the recents, the renamed commands and the tests know a row by it");
    assert_eq!(bigger.choice.key().as_deref(), Some(BIGGER), "what a person chose last is remembered by the English title in any language");
    assert_eq!(english_title(&bigger), "Text size: bigger");
    assert_eq!(
        bigger.keywords, "увеличить масштаб шрифт крупнее больше zoom in font larger increase",
        "the words of the table, and the English list after them where the two differ"
    );

    // Mended to the new fact: `Text size: smaller` and its list of words have their rows now, so the rule that a list the table has no words for is shown as it is,
    // and not said twice, is asked of a made-up list.
    let smaller = Entry::command(Command::Smaller);
    assert_eq!((smaller.title.as_str(), smaller.keywords.as_str()), ("Уменьшить текст", "уменьшить шрифт масштаб меньше zoom out font decrease"));
    assert_eq!(found_by("flurb blat"), "flurb blat");
}

#[test]
fn with_russian_english_words_find_the_row_by_its_english_title_and_its_english_words_and_russian_words_find_it_too() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let rows = rows();

    // The English title, whole and begun: the second title that the ranker holds up to the query.
    assert_eq!(found(&rows, "bigger text")[0], BIGGER);
    assert_eq!(found(&rows, "bigg")[0], BIGGER);
    // The words of the English list, which stay in the row's words beside the Russian ones.
    assert_eq!(found(&rows, "larger"), [BIGGER]);
    assert_eq!(sorted(found(&rows, "zoom")), [BIGGER, SMALLER]);
    // The title as it is shown, and a Russian word of the list. Mended to the new fact: the list of `Text size: smaller` has its Russian words now, and `масштаб` is one of them.
    assert_eq!(found(&rows, "увеличить")[0], BIGGER);
    assert_eq!(sorted(found(&rows, "масштаб")), [BIGGER, SMALLER]);
    // A row that the table has nothing for is found as it always was.
    assert_eq!(found(&rows, "new tab")[0], "cmd:New tab");

    // The letters that are what was typed are marked on the title that is drawn: for Russian letters, which that title has; for English ones
    // there is nothing on a Russian title to mark.
    assert_eq!(rank(&rows, "увел")[0].matched, [0, 1, 2, 3]);
    assert!(rank(&rows, "bigger")[0].matched.is_empty());
}

#[test]
fn with_russian_a_name_of_the_glossary_is_found_by_its_russian_word_and_by_the_english_one() {
    const THREAD: &str = "cmd:New Thread";
    const TASK: &str = "cmd:New task\u{2026}";
    let rows = || -> Vec<Entry> { [Command::NewChat, Command::NewTask, Command::Bigger].into_iter().map(Entry::command).collect() };

    // With English the row is what its code wrote, and the Russian word finds nothing.
    let english = rows();
    assert_eq!((english[0].title.as_str(), english[1].title.as_str()), ("New Thread", "New task\u{2026}"));
    assert!(found(&english, "тред").is_empty() && found(&english, "задача").is_empty());
    assert_eq!(found(&english, "thread")[0], THREAD);

    // With Russian the row is shown in the words of the glossary (Thread is Тред, a Task is a Задача) and keeps its English title as its key.
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let russian = rows();
    let (thread, task) = (russian[0].title.to_lowercase(), russian[1].title.to_lowercase());
    assert!(thread.contains("тред") && !thread.contains("thread"), "{thread}");
    assert!(task.contains("задач") && !task.contains("task"), "{task}");
    assert_eq!((english_title(&russian[0]), english_title(&russian[1])), ("New Thread", "New task\u{2026}"));

    // The English word finds the row that is shown in Russian, as the Russian word does.
    assert_eq!(found(&russian, "thread")[0], THREAD);
    assert_eq!(found(&russian, "new thread")[0], THREAD);
    assert_eq!(found(&russian, "тред")[0], THREAD);
    assert_eq!(found(&russian, "task")[0], TASK);
    assert_eq!(found(&russian, "new task")[0], TASK);
    assert_eq!(found(&russian, "задач")[0], TASK);
    // The words of the table's list for the row find it too: the English ones and the Russian ones, and a word that people used before the glossary was written.
    assert_eq!(found(&russian, "conversation")[0], THREAD);
    assert_eq!(found(&russian, "чат")[0], THREAD);
}

#[test]
fn the_ranker_holds_the_second_title_up_to_the_query_as_it_holds_the_shown_one() {
    let cand = |title| goto::Cand { title, detail: "", keywords: "" };
    let found = |query: &str, rows: &[(&'static str, &'static str)]| {
        let given = rows.iter().map(|&(shown, key)| (cand(shown), key));
        goto::rank_keyed(query, given, 10, goto::Reach::Meant).best.iter().map(|found| found.at).collect::<Vec<_>>()
    };
    let new_tab = [("Новая вкладка", "New tab")];
    assert_eq!(found("new tab", &new_tab), [0], "the English title finds a row that is shown in Russian");
    assert_eq!(found("новая", &new_tab), [0], "and the shown one still does");
    assert_eq!(found("new tab", &[("Новая вкладка", "")]), Vec::<usize>::new(), "no second title, nothing but the shown one is held up");
    assert_eq!(found("new tab", &[("New tab", "New tab")]), [0], "a second title that is the shown one costs nothing");
    assert_eq!(found("zzz", &new_tab), Vec::<usize>::new());

    // The row that the English words name as a whole stands above the one that only begins with them, as with English titles.
    let both = [("New tab group", ""), ("Новая вкладка", "New tab")];
    assert_eq!(found("new tab", &both), [1, 0]);
}

#[test]
fn a_counted_noun_of_the_palette_has_the_three_forms_of_russian_and_the_two_that_english_always_had() {
    for (kind, count, words) in [(Kind::File, 1, "1 more file"), (Kind::File, 5, "5 more files"), (Kind::Tab, 1, "1 more tab"), (Kind::Tab, 3, "3 more tabs"), (Kind::Words, 2, "2 more Threads")] {
        assert_eq!(goto::more_title(kind, count), words);
    }
    for (count, words) in [(0, "0 results"), (1, "1 result"), (2, "2 results"), (21, "21 results")] {
        assert_eq!(result_count(count), words);
    }

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (count, words) in [
        (1, "ещё 1 файл"),
        (2, "ещё 2 файла"),
        (4, "ещё 4 файла"),
        (5, "ещё 5 файлов"),
        (11, "ещё 11 файлов"),
        (21, "ещё 21 файл"),
        (22, "ещё 22 файла"),
        (25, "ещё 25 файлов"),
    ] {
        assert_eq!(goto::more_title(Kind::File, count), words);
    }
    for (count, words) in [(1, "1 результат"), (3, "3 результата"), (8, "8 результатов"), (21, "21 результат")] {
        assert_eq!(result_count(count), words);
    }
    // Mended to the new fact: `{n} more tab` has its counted row now, and the English is pinned in its two forms above.
    for (count, words) in [(1, "ещё 1 вкладка"), (3, "ещё 3 вкладки"), (5, "ещё 5 вкладок"), (21, "ещё 21 вкладка")] {
        assert_eq!(goto::more_title(Kind::Tab, count), words);
    }
}

#[test]
fn a_name_in_a_sentence_of_a_row_is_put_in_by_the_sentence_of_the_table_and_the_probe_does_not_move() {
    let probe = |entry: &Entry| probe_name(&entry.choice, &mut HashMap::new());
    let english = Entry::ssh_host("mini", "~/.ssh/config");
    assert_eq!(english.title, "Connect to mini");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let russian = Entry::ssh_host("mini", "~/.ssh/config");
    assert_eq!(russian.title, "Подключиться к mini");
    assert_eq!(russian.detail.as_deref(), Some("~/.ssh/config"), "what ssh says is not ours to translate");
    assert_eq!(probe(&russian), probe(&english));
}

#[test]
fn a_computer_row_has_its_english_sentence_among_its_words_on_a_russian_window_and_in_english_nothing_is_added() {
    const WORDS: &str = "machine computer remote ssh server host";
    const WORDS_RU: &str = "машина компьютер удалённый сервер хост";
    assert_eq!(Entry::ssh_host("mini", "~/.ssh/config").keywords, WORDS, "the title is the English sentence and is searched itself");
    assert_eq!(Entry::machine("old", "old", None, true).keywords, WORDS);
    assert_eq!(Entry::machine("old", "Old Mac", None, false).keywords, format!("{WORDS} old"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let known = Entry::ssh_host("mini", "~/.ssh/config");
    assert_eq!(known.title, "Подключиться к mini");
    // Mended to the new fact: the list of words has its Russian row now, and the English list and the English sentence with the name put in stand after it.
    assert_eq!(known.keywords, format!("{WORDS_RU} {WORDS} Connect to mini"), "the English sentence with the name put in, after the words");
    // Mended to the new fact: `Switch to {name}` has its row now, so it is told like the sentence above it: the Russian title, and the English sentence after the words.
    let open = Entry::machine("old", "old", None, true);
    assert_eq!((open.title.as_str(), open.keywords.as_str()), ("Переключиться на old", format!("{WORDS_RU} {WORDS} Switch to old").as_str()));
    // A sentence that the table has no words for is the English one already: it is not said twice.
    assert_eq!(found_by_title(WORDS.to_string(), "Flurb old", "Flurb {name}", &[("name", &"old" as &dyn std::fmt::Display)]), WORDS);

    let rows = [known, open];
    let hits = |query: &str| rank(&rows, query).iter().map(|hit| hit.entry).collect::<Vec<_>>();
    assert_eq!(hits("connect"), [0], "the English verb finds the row that is shown in Russian");
    assert_eq!(hits("подключ"), [0], "and so does the Russian one");
    assert_eq!(hits("switch"), [1]);
}

/// What scripts, the config, the recents and the shell know the rows of the commands and of the setup by, one line for each.
fn by_name() -> Vec<String> {
    let mut counts = HashMap::new();
    let mut names: Vec<String> = Command::ALL
        .iter()
        .map(|&command| {
            let choice = Choice::Command(command);
            format!("{} | {:?} | {:?} | {}", command.title(), command.key_id(), choice.key(), probe_name(&choice, &mut counts))
        })
        .collect();
    names.extend(Setup::ALL.iter().map(|&setup| format!("{} | {} | {:?}", setup.title(), setup.command(), Choice::Setup(setup).key())));
    names
}

#[test]
fn what_scripts_the_config_the_recents_and_the_shell_know_a_row_by_is_the_same_in_every_language() {
    let english = by_name();
    assert!(english.len() > 150, "every command and every setup row: {}", english.len());
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(by_name(), english);
}

/// A non-test source of the palette or of the find bar, with its name, its text (the `#[cfg(test)]` items blanked) and its literals.
fn sources() -> Vec<(String, String, Vec<Literal>)> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    let mut paths = vec![root().join("src/palette.rs"), root().join("src/search.rs")];
    walk(&root().join("src/palette"), &mut paths);
    paths
        .into_iter()
        .filter_map(|path| {
            let name = path.strip_prefix(root()).expect("under the root").to_string_lossy().replace('\\', "/");
            if is_test_file(&name) {
                return None;
            }
            let kept = without_test_items(&std::fs::read_to_string(&path).expect("a source"));
            let lits = literals(&kept);
            Some((name, kept, lits))
        })
        .collect()
}

/// A text that is a name for a machine and no word for a person: a probe's name, a key that a file keeps, a word of a command line, an
/// identifier of the config or of a tool.
fn is_a_name_for_a_machine(text: &str) -> bool {
    const KEYS: [&str; 13] =
        ["palette-", "nav-", "focus-", "cmd:", "agent:", "session:", "file:", "history:", "project:", "plugin:", "plugin-panel:", "setting:", "key-mode:"];
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == extra);
    KEYS.iter().any(|key| text.starts_with(key))
        || text.contains("$CURSIO_BIN")
        || text.starts_with("--")
        || text.contains(" --")
        || (one_word && text.contains('-') && made_of('-'))
        || (one_word && text.contains('_') && made_of('_'))
}

#[test]
fn no_probe_name_key_or_word_of_a_command_line_is_put_behind_the_language() {
    let sources = sources();
    assert!(sources.len() >= 4, "{:?}", sources.iter().map(|(name, ..)| name).collect::<Vec<_>>());
    for (file, _, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    let (_, palette, lits) = sources.iter().find(|(file, ..)| file == "src/palette.rs").expect("the palette's source");
    for name in ["nav-back", "nav-forward", "focus-next-area", "focus-previous-area", "palette-family-parent", "palette-thread-settings", "palette-list", "palette-card"] {
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in src/palette.rs");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} is behind the language");
    }
    let shell: Vec<&Literal> = lits.iter().filter(|lit| lit.text.contains("CURSIO_BIN")).collect();
    assert!(shell.len() >= 3, "the three command lines of the setup rows: {shell:?}");
    assert!(shell.iter().all(|lit| lit.wrapped.is_none()), "a command line is behind the language: {shell:?}");

    // The foot names its probe by the key it was given, which is English, and shows the words of the window beside it.
    assert!(palette.contains("probe::slug(what,"), "the foot's probe is named by the key");
    assert!(!palette.contains("slug(tr"), "a probe is named by words that the language can change");
}
