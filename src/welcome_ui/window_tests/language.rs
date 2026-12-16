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
    for words in ["  footer: [Continue]\n", &format!("  switch: on ({})\n", plan::SWITCH_WORDS)] {
        assert!(said.contains(words), "{words:?} in {said}");
    }
}

#[gpui_kit::test]
fn with_russian_the_words_that_are_drawn_are_russian_and_the_labels_of_the_description_are_not(cx: &mut TestAppContext) {
    let rows = || vec![ready(Agent::Claude), away(Agent::Codex)];
    let said = said_in(cx, Lang::Ru, rows());
    for words in ["  footer: [Продолжить]\n", "  switch: on (Настроить моих агентов, чтобы Cursio сообщал мне, когда кому-то из них нужна моя помощь)\n"] {
        assert!(said.contains(words), "{words:?} in {said}");
    }
    for old in ["Continue", "Set up my agents"] {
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
    for name in ["welcome-switch-words", "welcome-next"] {
        assert!(is_drawn(cx, handle, name), "{name} in {:?}", drawn(cx, handle));
    }
    // Continue is in the foot whatever the words in it are: the window does not push it out.
    let [x, y, w, h] = spots(cx, handle)["welcome-next"];
    let (width, height) = WIDE;
    assert!(x >= 0.0 && x + w <= width && y >= 0.0 && y + h <= height, "Continue is in the window: {x} {y} {w} {h}");
}

/// The one line under the marks, when there is a line (`plan::sign_in_line`, `plan::none_found`): it was English in a Russian window.
#[gpui_kit::test]
fn with_russian_the_one_line_under_the_marks_is_russian_and_with_english_it_has_the_old_words(cx: &mut TestAppContext) {
    let claude = Agent::Claude.title();
    let alone = || vec![signed_out(Agent::Claude), away(Agent::Codex)];
    let said = said_in(cx, Lang::Ru, alone());
    // Mended to the new fact: each line goes on after its first sentence to say where to go next, so the old words are the start of the line, and the rest has Russian words too.
    assert!(said.contains(&format!("  line: {claude}: нужно войти.")), "{said}");
    assert!(!said.lines().any(|line| line.starts_with("  line: ") && (line.contains("needs sign-in") || line.contains("Settings"))), "{said}");
    assert!(said_in(cx, Lang::En, alone()).contains(&format!("  line: {claude} needs sign-in.")));
    let none = said_in(cx, Lang::Ru, vec![away(Agent::Codex)]);
    // Mended to the new fact: the sentence is followed by where to go next after a colon (it is the line that the palette says too), and the words of the page that follow are Russian too.
    assert!(none.contains("  line: На этом Mac не найден ни один агент: "), "{none}");
    assert!(!none.lines().any(|line| line.starts_with("  line: ") && (line.contains("No agent") || line.contains("Settings"))), "{none}");
    assert!(said_in(cx, Lang::En, vec![away(Agent::Codex)]).contains("  line: No agent found on this Mac: "));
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
    // Mended to the new words: the English line said `You can undo it` before the notices were put in plainer words.
    assert_eq!(said(Lang::En, &five), "Cursio is set up for 5 agents. Undo it in Settings, Agents.");
    // Mended to the new fact: the line names Settings and its page in Russian, in the case that the sentence needs (в Настройках, the page «Агенты»).
    assert_eq!(said(Lang::Ru, &five), "Cursio настроен для: 5 агентов. Отменить можно в Настройках, на странице «Агенты».");
    assert_eq!(said(Lang::Ru, &five[..4]), "Cursio настроен для: 4 агента. Отменить можно в Настройках, на странице «Агенты».");
    assert_eq!(said(Lang::Ru, &five[..1]), format!("Cursio настроен для: {}. Отменить можно в Настройках, на странице «Агенты».", Agent::Claude.title()));
}

/// The lines that a dry run says of a file (`change {file}: 3 lines become 12`) stand in the review in the window's language, and in English they are what the writer says: a line of another
/// shape is left as it is.
#[test]
fn a_dry_runs_lines_about_a_file_are_said_in_the_language_of_the_window_and_any_other_line_is_left_alone() {
    use super::super::choosing::in_words;
    let lines = ["change ~/.claude/settings.json: 0 lines become 104", "change ~/.codex/hooks.json: 1 line becomes 81", "change ~/.codex/config.toml: nothing, it is as wanted"];
    for line in lines {
        assert_eq!(in_words(line).as_deref(), Some(line), "in English the line is the writer's own");
    }
    for other in ["link Cursio's skill at ~/.codex/skills/cursio", "change ~/x: many lines become 3", "change ~/x: 3 words become 12"] {
        assert_eq!(in_words(other), None, "{other}");
    }
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (line, numbers) in lines.into_iter().zip([&["104"][..], &["81"][..], &[][..]]) {
        let said = in_words(line).expect("a line of the shape");
        let path = line.split(' ').nth(1).expect("a path").trim_end_matches(':');
        assert!(said.contains(path) && numbers.iter().all(|number| said.contains(number)), "{said}");
        assert!(!said.contains("become") && !said.contains("nothing"), "the Russian window says no English: {said}");
    }
}
