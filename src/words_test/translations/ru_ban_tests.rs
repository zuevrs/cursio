//! The words that the Russian window does not say, as `BANNED` is for English. A Thread is not a chat (`чат`), a Worktree is not a working copy, an Automation is not a schedule and a
//! Project is not a workspace: the glossary of the Russian interface has one word for each name, and a row that puts the old word in its place brings back what the window dropped in
//! English. A row is excused where its English text says the old word itself, as the rows of words to search by do (`thread chat conversation new agent`: they keep the old words on
//! purpose, so that a person who types one still finds the row) and as a text about a chat of another program does.
//!
//! The second half is the spelling of the glossary: a row that is a name and nothing else says the glossary's word, with its capital, and a counted noun that stands right after its
//! count says the form that the slot needs (`1 Тред`, `2 Треда`, `5 Тредов`).

use super::*;

/// A word, or a run of words that follow one another, that no Russian row says: the stems of its words (each the beginning of one word, in any case and number), whether the case of
/// the word matters (`exact`: `Тред` is a name and keeps its capital, as `Thread` does), the English words that excuse a row when its English text has one of them, and what the
/// window says in its place.
struct Banned {
    stems: &'static [&'static str],
    exact: bool,
    excused_by: &'static [&'static str],
    say: &'static str,
}

/// The words that stand where the glossary has a word for a name of the window.
const RU_BANNED: &[Banned] = &[
    Banned { stems: &["чат"], exact: false, excused_by: &["chat"], say: "Тред" },
    Banned { stems: &["разговор"], exact: false, excused_by: &["conversation", "talk"], say: "Тред" },
    Banned { stems: &["тред"], exact: true, excused_by: &["thread"], say: "Тред, with its capital" },
    Banned { stems: &["рабоч", "копи"], exact: false, excused_by: &["copy", "copies"], say: "рабочее дерево" },
    Banned { stems: &["расписани"], exact: false, excused_by: &["schedule"], say: "автоматизация" },
    Banned { stems: &["рабоч", "пространств"], exact: false, excused_by: &["workspace"], say: "проект" },
    Banned { stems: &["воркспейс"], exact: false, excused_by: &["workspace"], say: "проект" },
    Banned { stems: &["машин"], exact: false, excused_by: &["machine"], say: "компьютер" },
    Banned { stems: &["хук"], exact: false, excused_by: &["hook"], say: "статус" },
    Banned { stems: &["ACP"], exact: true, excused_by: &["ACP"], say: "Тред" },
    Banned { stems: &["TSP"], exact: true, excused_by: &["TSP"], say: "экран агента" },
    Banned { stems: &["OSC"], exact: true, excused_by: &["OSC"], say: "what it does" },
    Banned { stems: &["CoW"], exact: true, excused_by: &["CoW"], say: "рабочее дерево" },
];

/// The entry of `RU_BANNED` whose words are `stems`.
fn ban(stems: &[&str]) -> &'static Banned {
    RU_BANNED.iter().find(|ban| ban.stems == stems).unwrap_or_else(|| panic!("no ban of {stems:?}"))
}

/// The words of a text as a person reads them (a hole and what stands between backticks are taken out, as `read_of` does), in the order they stand, each with its own case.
fn words_of(text: &str) -> Vec<String> {
    read_of(text).split(|ch: char| !ch.is_alphabetic()).filter(|word| !word.is_empty()).map(str::to_string).collect()
}

/// Whether the words say what `ban` bans: a word that begins with each of its stems, one after another.
fn says(words: &[String], ban: &Banned) -> bool {
    words.windows(ban.stems.len()).any(|run| {
        run.iter().zip(ban.stems).all(|(word, stem)| if ban.exact { word.starts_with(*stem) } else { word.to_lowercase().starts_with(*stem) })
    })
}

/// Whether the English text of a row says the old word itself, so that the row may too.
fn excused(key: &str, ban: &Banned) -> bool {
    let key = if ban.exact { key.to_string() } else { key.to_lowercase() };
    ban.excused_by.iter().any(|english| key.contains(*english))
}

/// What is wrong with the Russian words of the rows of `table` against `RU_BANNED`: `(line, what)`, each form of a counted noun read.
fn banned_in(table: &str) -> Vec<(usize, String)> {
    let mut wrong = Vec::new();
    for (line, row) in i18n::rows(table) {
        let (key, said): (&str, Vec<&str>) = match row {
            Row::Words { key, words } => (key, vec![words]),
            Row::Counted { key, forms } => (key, forms.to_vec()),
            Row::Bad => continue,
        };
        for words in said {
            let spoken = words_of(words);
            for ban in RU_BANNED.iter().filter(|ban| says(&spoken, ban) && !excused(key, ban)) {
                wrong.push((line, format!("{words:?} says `{}`, and the Russian window says {}", ban.stems.join(" "), ban.say)));
            }
        }
    }
    wrong
}

#[test]
fn a_russian_word_that_the_window_does_not_say_is_found_unless_the_english_text_says_its_own() {
    let table = "# a note\n\
        Open the Thread\tОткрыть чат\n\
        Open the Thread\tОткрыть Тред\n\
        Open the chat of Cursor\tОткрыть чат Cursor\n\
        thread chat conversation new agent\tтред чат разговор новый агент\n\
        A Worktree of the task\tРабочая копия задачи\n\
        {n} Worktree\t{n} рабочее дерево\t{n} рабочих копии\t{n} рабочих копий\n\
        Automations\tРасписания\n\
        Open the project\tОткрыть рабочее пространство\n\
        Open the project\tОткрыть рабочее место\n\
        Open the Thread\tоткрыть тред\n\
        Open the thread of the side question\tоткрыть тред\n\
        Which computer\tКакая машина\n\
        Hooks installed\tХуки установлены\n\
        The ACP of a Thread\tACP Треда\n\
        A Thread\tACP Треда\n";
    let found = banned_in(table);
    let lines: Vec<usize> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(
        lines,
        [2, 6, 7, 7, 8, 9, 11, 13, 16],
        "a chat, a working copy (each form of a counted noun), a schedule, a workspace, a Thread with a small letter, a machine and the ACP of a row that does not say it: {found:?}"
    );
    assert!(found[0].1.contains("чат") && found[0].1.contains("Тред"), "the fault says the word and what the window says: {:?}", found[0]);
}

#[test]
fn a_run_of_words_is_banned_only_when_they_follow_one_another_and_a_name_keeps_its_capital() {
    let working_copy = ban(&["рабоч", "копи"]);
    assert!(says(&words_of("Рабочая копия задачи"), working_copy));
    assert!(says(&words_of("Убрать рабочую копию"), working_copy));
    assert!(!says(&words_of("Рабочая папка, копия файла"), working_copy), "a word between them");
    assert!(!says(&words_of("Копия рабочая"), working_copy), "in the other order");
    assert!(!says(&words_of("Копировать"), working_copy));
    let thread = ban(&["тред"]);
    assert!(says(&words_of("открыть тред"), thread));
    assert!(says(&words_of("все треды"), thread));
    assert!(!says(&words_of("Открыть Тред"), thread), "the name with its capital is the word of the glossary");
    assert!(!says(&words_of("Открыть `тред`"), thread), "what stands between backticks is code");
    assert!(!says(&words_of("Открыть {тред}"), thread), "a hole is a value");
}

#[test]
fn no_russian_row_says_a_word_that_the_window_dropped() {
    let wrong = banned_in(RU);
    assert!(
        wrong.is_empty(),
        "The Russian window has one word for each name (`GLOSSARY`): a chat, a working copy, a schedule and a workspace are not the words of a Thread, a Worktree, an Automation and a Project. \
         A row that says an old word on purpose, as a row of words to search by does, has the English word in its text. Mend these rows:\n{}",
        wrong.iter().map(|(line, what)| format!("i18n/ru.tsv:{line}: {what}")).collect::<Vec<_>>().join("\n")
    );
}

/// A name of the glossary as the rows say it: the English name and its plural, the Russian word of each as a row of that name alone has it, and the three forms that a noun takes
/// after a count (`1 Тред`, `2 Треда`, `5 Тредов`: the form of one, of two to four, and of the rest).
struct Name {
    english: &'static str,
    plural: &'static str,
    alone: [&'static str; 2],
    counted: [&'static str; 3],
}

const NAMES: &[Name] = &[
    Name { english: "Thread", plural: "Threads", alone: ["Тред", "Треды"], counted: ["Тред", "Треда", "Тредов"] },
    Name { english: "Worktree", plural: "Worktrees", alone: ["Рабочее дерево", "Рабочие деревья"], counted: ["рабочее дерево", "рабочих дерева", "рабочих деревьев"] },
    Name { english: "Automation", plural: "Automations", alone: ["Автоматизация", "Автоматизации"], counted: ["автоматизация", "автоматизации", "автоматизаций"] },
    Name { english: "Project", plural: "Projects", alone: ["Проект", "Проекты"], counted: ["проект", "проекта", "проектов"] },
    Name { english: "Session", plural: "Sessions", alone: ["Сессия", "Сессии"], counted: ["сессия", "сессии", "сессий"] },
    Name { english: "Manager", plural: "Managers", alone: ["Менеджер", "Менеджеры"], counted: ["менеджер", "менеджера", "менеджеров"] },
    Name { english: "Board", plural: "Boards", alone: ["Доска", "Доски"], counted: ["доска", "доски", "досок"] },
    Name { english: "Pane", plural: "Panes", alone: ["Панель", "Панели"], counted: ["панель", "панели", "панелей"] },
    Name { english: "Computer", plural: "Computers", alone: ["Компьютер", "Компьютеры"], counted: ["компьютер", "компьютера", "компьютеров"] },
    Name { english: "Task", plural: "Tasks", alone: ["Задача", "Задачи"], counted: ["задача", "задачи", "задач"] },
    Name { english: "Folder", plural: "Folders", alone: ["Папка", "Папки"], counted: ["папка", "папки", "папок"] },
    Name { english: "Terminal", plural: "Terminals", alone: ["Терминал", "Терминалы"], counted: ["терминал", "терминала", "терминалов"] },
];

/// The stems by which the glossary knows the words of a name (`GLOSSARY`).
fn stems_of(english: &str) -> &'static [&'static str] {
    GLOSSARY.iter().find(|(name, ..)| *name == english).map(|(_, _, stems)| *stems).unwrap_or_else(|| panic!("{english} is no name of the glossary"))
}

/// What is wrong with a form of a counted noun that is a count and then a name of the glossary (a form that begins with anything else is left to its sentence: `для {n} компьютера`
/// puts the name in the case that the word before it asks for): the name must be said in the form that the slot of the form needs.
fn slot_fault(form: &str, slot: usize, name: &Name) -> Option<String> {
    let rest = form.strip_prefix('{')?.split_once('}')?.1.strip_prefix(' ')?;
    let written = words_of(rest);
    let spoken: Vec<String> = written.iter().map(|word| word.to_lowercase()).collect();
    let stems = stems_of(name.english);
    if spoken.len() < stems.len() || !spoken.iter().zip(stems).all(|(word, stem)| stem.split('|').any(|stem| word.starts_with(stem))) {
        return None;
    }
    // As it is written: a Thread keeps its capital after a count too, and the others do not have one there.
    let right: Vec<&str> = name.counted[slot].split(' ').collect();
    let says_it = written.len() >= right.len() && written.iter().zip(&right).all(|(said, word)| said == word);
    (!says_it).then(|| format!("{form:?} counts the {} in another form than the one that its slot takes, {:?}", name.english, name.counted[slot]))
}

/// What is wrong, against `NAMES`, with the rows of `table`: a row that is a name and nothing else says the glossary's word, and a counted row whose form is a count and then a name
/// says the form of its slot, not another one.
fn misspelt_in(table: &str) -> Vec<(usize, String)> {
    let mut wrong = Vec::new();
    for (line, row) in i18n::rows(table) {
        match row {
            Row::Words { key, words } => {
                let (key, words) = (i18n::unescape(key), i18n::unescape(words));
                for name in NAMES {
                    for (english, spelt) in [(name.english, name.alone[0]), (name.plural, name.alone[1])] {
                        if key == english && words != spelt {
                            wrong.push((line, format!("the row {key:?} says {words:?}, and the glossary spells it {spelt:?}")));
                        }
                    }
                }
            }
            Row::Counted { forms, .. } => {
                for (slot, form) in forms.iter().enumerate() {
                    wrong.extend(NAMES.iter().filter_map(|name| slot_fault(form, slot, name)).map(|fault| (line, fault)));
                }
            }
            Row::Bad => {}
        }
    }
    wrong
}

#[test]
fn a_name_that_a_row_says_alone_is_spelt_as_the_glossary_spells_it_and_a_count_takes_the_form_of_its_slot() {
    let table = "# a note\n\
        Thread\tТред\n\
        Thread\tтред\n\
        Threads\tТреды\n\
        Threads\tТред\n\
        Worktree\tРабочее дерево\n\
        Worktree\tРабочая копия\n\
        Open the Thread\tОткрыть чат\n\
        {n} Thread\t{n} Тред\t{n} Треда\t{n} Тредов\n\
        {n} Thread\t{n} Тред\t{n} Треды\t{n} Тредов\n\
        {n} Thread\t{n} Тред\t{n} Треда\t{n} Треда\n\
        {n} Worktree\t{n} рабочее дерево\t{n} рабочих дерева\t{n} рабочих деревьев\n\
        {n} Worktree\t{n} рабочее дерево\t{n} рабочих деревьев\t{n} рабочих деревьев\n\
        for {n} computer\tдля {n} компьютера\tдля {n} компьютеров\tдля {n} компьютеров\n\
        {n} more thing\tещё {n} Тред\tещё {n} Треда\tещё {n} Тредов\n";
    let found = misspelt_in(table);
    let lines: Vec<usize> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(
        lines,
        [3, 5, 7, 10, 11, 13],
        "a name spelt with a small letter, in the other number or in another word, and a slot in the form of another one; a count after a preposition or a word is left to its sentence: {found:?}"
    );
}

#[test]
fn every_row_that_is_a_name_of_the_glossary_is_spelt_as_the_glossary_spells_it() {
    let wrong = misspelt_in(RU);
    assert!(
        wrong.is_empty(),
        "A row that is the name of the glossary and nothing else says its word with its capital (`Тред`, `Рабочее дерево`), and a counted noun that stands right after its count takes the form of its slot \
         (`1 Тред`, `2 Треда`, `5 Тредов`). Mend these rows:\n{}",
        wrong.iter().map(|(line, what)| format!("i18n/ru.tsv:{line}: {what}")).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn the_names_of_this_file_are_the_names_of_the_glossary_and_say_its_words_in_every_form() {
    assert_eq!(NAMES.len(), GLOSSARY.len(), "a name of the glossary that this file does not spell, or one more");
    for (english, russian, stems) in GLOSSARY {
        let name = NAMES.iter().find(|name| name.english == *english).unwrap_or_else(|| panic!("{english} is a name of the glossary and has no spelling here"));
        assert_eq!(name.alone[0], *russian, "the word of {english} as the glossary spells it");
        assert_eq!(name.plural, format!("{english}s"), "the plural of {english}");
        for form in name.alone.iter().chain(name.counted.iter()) {
            assert!(says_in_russian(form, stems), "{form:?} does not say the glossary's word for {english}");
        }
        assert_eq!(name.counted.iter().collect::<BTreeSet<_>>().len(), 3, "the three forms of {english} are three: the slot of a count is told by the form");
    }
}
