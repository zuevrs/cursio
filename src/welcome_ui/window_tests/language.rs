//! The Welcome in the language of the window (`i18n`, `i18n/ru.tsv`): with English it says the words it always said, with Russian the words that
//! it draws are Russian, and what is drawn does not depend on the language. The test platform gives no text back, so the words are read from the
//! description, which says what is drawn (its labels, and the shape of the dump, stay English in both).

use super::*;
use crate::i18n::{self, Lang};

/// What the description of the Welcome over these agents says while the window speaks `lang` (the language is given back when the test ends).
fn said_in(cx: &mut TestAppContext, lang: Lang, rows: Vec<Row>) -> String {
    let _speaking = crate::testkit::i18n::forced::speak(lang);
    let (_guard, _handle, view) = welcome_window(cx, rows, None, WIDE);
    describe(cx, &view)
}

/// The labels of a description, in order: what stands before the first colon of each line.
fn labels(said: &str) -> Vec<String> {
    said.lines().map(|line| line.split(": ").next().unwrap_or_default().trim().to_string()).collect()
}

#[gpui_kit::test]
fn with_english_the_welcome_says_the_words_it_always_said(cx: &mut TestAppContext) {
    // A test asks for no language: it is English, whatever this Mac says and whatever its settings file has.
    assert_eq!(i18n::lang(), Lang::En);
    let (_guard, _handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let said = describe(cx, &view);
    let (sentence, update) = (format!("  sentence: {}\n", plan::ONE_SENTENCE), format!("  update line: {}\n", plan::UPDATE_LINE));
    let words: [&str; 5] = [
        "  footer: [Continue]\n",
        "  switch: on (Let Cursio watch and teach my agents)\n",
        "  exactly: closed [What exactly?]\n",
        &sentence,
        &update,
    ];
    for words in words {
        assert!(said.contains(words), "{words:?} in {said}");
    }
}

#[gpui_kit::test]
fn with_russian_the_words_that_are_drawn_are_russian_and_the_labels_of_the_description_are_not(cx: &mut TestAppContext) {
    let rows = || vec![ready(Agent::Claude), away(Agent::Codex)];
    let said = said_in(cx, Lang::Ru, rows());
    for words in [
        "  footer: [Продолжить]\n",
        "  switch: on (Разрешить Cursio следить за моими агентами и учить их)\n",
        "  exactly: closed [Что именно?]\n",
        "  sentence: Cursio следит за вашими агентами, чтобы сообщить, когда кому-то из них нужны вы",
        "  update line: Раз в день Cursio спрашивает у GitHub, npm и страниц загрузки ваших агентов",
    ] {
        assert!(said.contains(words), "{words:?} in {said}");
    }
    for old in ["Continue", "What exactly?", "Let Cursio watch", "Cursio watches your agents", "Once a day"] {
        assert!(!said.contains(old), "{old:?} is still in {said}");
    }
    // The description is the same one in English: the same lines, with the same labels, in the same order.
    let english = said_in(cx, Lang::En, rows());
    assert_eq!(labels(&said), labels(&english), "{said}\n{english}");
}

#[gpui_kit::test]
fn with_russian_the_welcome_draws_the_same_controls_under_the_same_names(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let (_guard, handle, _view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    for name in ["welcome-switch-words", "welcome-update-line", "welcome-exactly", "welcome-next"] {
        assert!(is_drawn(cx, handle, name), "{name} in {:?}", drawn(cx, handle));
    }
    // Continue is in the foot whatever the words in it are: the window does not push it out.
    let [x, y, w, h] = spots(cx, handle)["welcome-next"];
    let (width, height) = WIDE;
    assert!(x >= 0.0 && x + w <= width && y >= 0.0 && y + h <= height, "Continue is in the window: {x} {y} {w} {h}");
}

/// The line under the marks that says who is ready, and the line of an agent that has to sign in (`plan::ready_line`, `plan::sign_in_line`): they were English in a Russian window.
#[gpui_kit::test]
fn with_russian_the_line_that_says_who_is_ready_and_the_line_to_sign_in_are_russian_and_with_english_they_are_the_old_words(cx: &mut TestAppContext) {
    let (claude, codex, cursor) = (Agent::Claude.title(), Agent::Codex.title(), Agent::Cursor.title());
    let rows = || vec![ready(Agent::Claude), ready(Agent::Codex), signed_out(Agent::Cursor)];
    let said = said_in(cx, Lang::Ru, rows());
    assert!(said.contains(&format!("  line: {claude} и {codex} готовы\n")), "two are ready, and the word is the one for many: {said}");
    assert!(said.contains(&format!("  line: {cursor}: нужно войти [Sign in]\n")), "{said}");
    // The lines under the marks, and only those: the rows above them name each state in English for a script, in any language (`Cursor Agent: needs sign-in [Sign in]`).
    let lines: Vec<&str> = said.lines().filter(|line| line.starts_with("  line: ")).collect();
    assert_eq!(lines.len(), 2, "one line for who is ready and one for who has to sign in: {said}");
    for old in ["are ready", "needs sign-in", " and "] {
        assert!(lines.iter().all(|line| !line.contains(old)), "{old:?} is still in {lines:?}");
    }
    let alone = said_in(cx, Lang::Ru, vec![ready(Agent::Claude)]);
    assert!(alone.contains(&format!("  line: {claude} готов\n")), "one is ready, and the word is the one for one: {alone}");
    let three = said_in(cx, Lang::Ru, vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Pi)]);
    assert!(three.contains(&format!("  line: {claude}, {codex} и {} готовы\n", Agent::Pi.title())), "{three}");
    let english = said_in(cx, Lang::En, rows());
    assert!(english.contains(&format!("  line: {claude} and {codex} are ready\n")), "{english}");
    assert!(english.contains(&format!("  line: {cursor} needs sign-in [Sign in]\n")), "{english}");
}

#[gpui_kit::test]
fn the_line_about_no_agent_has_its_russian_words_and_the_english_ones_when_the_language_is_english(cx: &mut TestAppContext) {
    let none = said_in(cx, Lang::Ru, vec![away(Agent::Codex)]);
    assert!(none.contains("  line: На этом Mac не найден ни один агент [Show how to install]\n"), "{none}");
    assert!(said_in(cx, Lang::En, vec![away(Agent::Codex)]).contains("  line: No agent found on this Mac [Show how to install]\n"));
}

#[test]
fn a_failure_is_said_in_russian_with_what_the_system_said_as_it_said_it() {
    let title = Agent::Claude.title();
    let lines = vec![format!("cursio: {title}: could not write settings.json (os error 13)")];
    assert_eq!(why_not(Agent::Claude, &lines), format!("{title} could not be set up: could not write settings.json."));
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(why_not(Agent::Claude, &lines), format!("Не удалось настроить {title}: could not write settings.json."));
    assert_eq!(why_not(Agent::Claude, &[]), format!("Не удалось настроить {title}: не удалось записать его настройки."));
}

/// A window that keeps its data in a folder of its own (a trial) writes nothing in the folders of the agents and says so (`agents_page::left_alone`), and Continue shows that as a
/// failure line: in a Russian window the reason is Russian too, so the sentence has no English in it but the agent's name (b3188).
#[test]
fn the_reason_that_a_trial_window_gives_for_writing_nothing_is_russian_in_a_russian_window() {
    use crate::testkit::scratch::Scratch;
    let (data, home) = (Scratch::new("welcome-trial-data"), Scratch::new("welcome-trial-home"));
    data.create();
    home.create();
    let trial = agents_page::Places::trial_under(data.path(), home.path());
    let title = Agent::Claude.title();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // The line is made while the window speaks Russian, as it is when Continue is pressed.
    let lines = agents_page::change(&trial, Agent::Claude, false);
    assert_eq!(lines.len(), 1, "the window says once that it leaves the folders as they are: {lines:?}");
    let said = why_not(Agent::Claude, &lines);
    assert!(said.starts_with(&format!("Не удалось настроить {title}: ")), "{said}");
    let without_the_name = said.replace(title, "");
    assert!(!without_the_name.chars().any(|letter| letter.is_ascii_alphabetic()), "English is left in the line: {said}");
}

#[test]
fn a_count_of_agents_takes_the_russian_form_of_its_count_and_a_short_list_is_named() {
    let five = [Agent::Claude, Agent::Codex, Agent::Gemini, Agent::Cursor, Agent::Grok];
    let said = |lang: Lang, agents: &[Agent]| {
        let _speaking = crate::testkit::i18n::forced::speak(lang);
        plan::told(agents, &[]).expect("a line")
    };
    assert_eq!(said(Lang::En, &five), "Cursio is set up for 5 agents. You can undo it in Settings, Agents.");
    // Mended to the new fact: the line names Settings and its page in Russian, in the case that the sentence needs (в Настройках, the page «Агенты»).
    assert_eq!(said(Lang::Ru, &five), "Cursio настроен для: 5 агентов. Отменить можно в Настройках, на странице «Агенты».");
    assert_eq!(said(Lang::Ru, &five[..4]), "Cursio настроен для: 4 агента. Отменить можно в Настройках, на странице «Агенты».");
    assert_eq!(said(Lang::Ru, &five[..1]), format!("Cursio настроен для: {}. Отменить можно в Настройках, на странице «Агенты».", Agent::Claude.title()));
}
