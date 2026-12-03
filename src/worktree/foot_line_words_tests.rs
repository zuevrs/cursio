//! The line at the foot of the window about merged Tasks (`clean::line_for`), in the language of the window: whole sentences for the one that was cleaned and the one that stays, the day and the
//! count of files and commits each in the form that its number takes, and no English left in what the table has the words for.

use super::*;
use crate::i18n::{self, Lang};
use std::path::PathBuf;

fn cleaned(name: &str, days_ago: i64) -> Outcome {
    Outcome {
        project: PathBuf::from("/p/app"),
        folder: PathBuf::from(format!("/p/app-worktrees/{name}")),
        name: name.to_string(),
        branch: format!("cursio/{name}"),
        number: 12,
        days_ago,
        what: What::Cleaned { branch_kept: true },
    }
}

fn stays(name: &str, why: Why) -> Outcome {
    Outcome { what: What::Stays(why), ..cleaned(name, 9) }
}

#[test]
fn the_line_that_says_what_was_cleaned_takes_the_form_of_its_day_in_russian() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let said = |days| line_for(&[cleaned("fix", days)]).expect("a line");
    assert_eq!(said(0), "Очищено рабочее дерево fix: его пулл-реквест #12 слит сегодня. Ветка сохранена.");
    assert_eq!(said(1), "Очищено рабочее дерево fix: его пулл-реквест #12 слит 1 день назад. Ветка сохранена.");
    assert_eq!(said(3), "Очищено рабочее дерево fix: его пулл-реквест #12 слит 3 дня назад. Ветка сохранена.");
    assert_eq!(said(11), "Очищено рабочее дерево fix: его пулл-реквест #12 слит 11 дней назад. Ветка сохранена.");
    assert_eq!(said(21), "Очищено рабочее дерево fix: его пулл-реквест #12 слит 21 день назад. Ветка сохранена.");
    let gone = Outcome { what: What::Cleaned { branch_kept: false }, ..cleaned("fix", 2) };
    assert_eq!(
        line_for(&[gone, cleaned("docs", 0)]).as_deref(),
        Some("Очищено рабочих деревьев слитых задач: 2 (fix, docs). Ветка, которую git признал слитой, удалена вместе со своим рабочим деревом, а остальные сохранены.")
    );
}

#[test]
fn the_line_that_says_what_stays_gives_its_reason_in_russian_in_the_form_that_its_count_takes() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let reason = |why| line_for(&[stays("docs", why)]).expect("a line");
    assert_eq!(reason(Why::Locked), "Рабочее дерево docs остаётся: оно заблокировано.");
    assert_eq!(reason(Why::Open), "Рабочее дерево docs остаётся: в нём открыта вкладка.");
    assert_eq!(reason(Why::Changed(1)), "Рабочее дерево docs остаётся: 1 файл в нём не зафиксирован.");
    assert_eq!(reason(Why::Changed(2)), "Рабочее дерево docs остаётся: 2 файла в нём не зафиксированы.");
    assert_eq!(reason(Why::Changed(5)), "Рабочее дерево docs остаётся: 5 файлов в нём не зафиксированы.");
    assert_eq!(reason(Why::AfterTheMerge(Some(1))), "Рабочее дерево docs остаётся: 1 коммит из него появился после слияния.");
    assert_eq!(reason(Why::AfterTheMerge(Some(3))), "Рабочее дерево docs остаётся: 3 коммита из него появились после слияния.");
    assert_eq!(reason(Why::AfterTheMerge(None)), "Рабочее дерево docs остаётся: его коммиты не удалось сравнить со слитым пулл-реквестом.");
    assert_eq!(reason(Why::Git("index is busy".to_string())), "Рабочее дерево docs остаётся: git не стал его убирать: index is busy.");
    assert_eq!(
        line_for(&[stays("a", Why::Locked), stays("b", Why::Open)]).as_deref(),
        Some("Слитые рабочие деревья остаются, потому что в них можно что-то потерять: 2 (a, b).")
    );
}

#[test]
fn the_english_of_the_line_is_what_it_was_and_the_history_file_keeps_its_own_words() {
    assert_eq!(
        line_for(&[cleaned("fix", 8), stays("docs", Why::AfterTheMerge(Some(2)))]).as_deref(),
        Some("Cleaned the Worktree of fix: its pull request #12 was merged 8 days ago. The branch is kept. The Worktree of docs stays: 2 commits of it came after the merge.")
    );
    let _speaking = i18n::forced::speak(Lang::Ru);
    assert!(words_of(&cleaned("fix", 8)).contains("merged 8 days ago"), "the history file says its words in English whatever the window speaks");
}
