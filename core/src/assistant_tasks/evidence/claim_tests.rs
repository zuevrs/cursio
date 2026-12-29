//! What an assistant says of its checks is read for two claims, kept apart from the checks, and judged only by checks that were seen. No test here pins a word that a person reads.

use super::*;

fn counted(name: &str, ended: Ended, currency: Currency) -> Check {
    let seen = Observed { key: name.into(), name: name.into(), source: Source::Thread { call: name.into() }, ended, order: 0, visible: Visible::default(), page: None };
    Check { outcome: ended.outcome(), seen, currency }
}

fn said(text: &str) -> Vec<Said> {
    statements(text).into_iter().map(|statement| statement.said).collect()
}

#[test]
fn a_sentence_that_says_checks_passed_is_a_claim_of_a_pass() {
    for text in [
        "All tests pass.",
        "I ran cargo test and all 42 tests passed.",
        "The build is green.",
        "cargo clippy is clean",
        "CI is green now",
        "No failures, all checks pass",
        "cargo test: 0 failed, 12 passed",
        "Lint and typecheck succeeded.",
        "Все тесты прошли успешно.",
        "Сборка зелёная",
    ] {
        assert_eq!(said(text), [Said::Passed], "{text}");
    }
}

#[test]
fn a_sentence_that_takes_it_back_asks_or_looks_ahead_is_no_claim_of_a_pass() {
    for text in [
        "Tests did not pass.",
        "The tests fail on the second case.",
        "Please make sure the tests pass.",
        "The tests should pass.",
        "If the tests pass, merge it.",
        "Do the tests pass?",
        "The build will be green once the dependency is updated.",
        "I haven't checked whether the suite passes.",
        "Тесты не прошли.",
        "Нужно проверить, что тесты проходят.",
        "I renamed the function and removed the clean-up code.",
        "",
    ] {
        assert!(said(text).is_empty(), "{text}");
    }
}

#[test]
fn a_sentence_that_says_nothing_was_run_is_a_claim_of_no_run() {
    for text in ["I did not run the tests.", "I couldn't run the test suite here.", "The tests were not run.", "Тесты не запускались.", "Done, without running the checks."] {
        assert_eq!(said(text), [Said::NotRun], "{text}");
    }
}

#[test]
fn each_sentence_of_a_report_is_read_and_the_order_is_kept() {
    let found = statements("Changed the parser.\nAll tests pass. I did not run the linter; the build is green.");
    let said: Vec<Said> = found.iter().map(|statement| statement.said).collect();
    assert_eq!(said, [Said::Passed, Said::NotRun, Said::Passed]);
}

#[test]
fn what_is_kept_of_a_sentence_is_one_line_cut_and_without_a_secret() {
    let found = statements("All tests pass (Authorization: Bearer abcdef0123456789).");
    assert_eq!(found.len(), 1);
    assert!(!found[0].text.contains("abcdef0123456789"), "{}", found[0].text);
    let long = format!("All tests pass {}", "x".repeat(1000));
    let found = statements(&long);
    assert!(found[0].text.chars().count() <= claim::MOST_SENTENCE);
    assert!(!found[0].text.contains('\n'));
}

#[test]
fn a_report_is_read_for_no_more_than_a_bound() {
    let many = "All tests pass.\n".repeat(50);
    assert_eq!(statements(&many).len(), claim::MOST_STATEMENTS);
    let huge = format!("{}All tests pass.", "word ".repeat(10_000));
    assert!(statements(&huge).is_empty(), "the end of a report beyond the bound is not read");
}

#[test]
fn a_pass_is_supported_only_by_a_check_that_passed() {
    let pass = statements("All tests pass.").remove(0);
    assert_eq!(judge(&pass, &[]), Verdict::Unsupported, "no check was seen");
    let checks = [counted("cargo test", Ended::Zero, Currency::Current)];
    assert_eq!(judge(&pass, &checks), Verdict::Supported { by: vec!["cargo test".into()] });
}

#[test]
fn a_pass_that_a_failed_process_contradicts_is_said_to_be_contradicted() {
    let pass = statements("All tests pass.").remove(0);
    let checks = [counted("cargo test", Ended::Code(101), Currency::Current), counted("cargo clippy", Ended::Zero, Currency::Current)];
    assert_eq!(judge(&pass, &checks), Verdict::Contradicted { by: vec!["cargo test".into()] });
}

#[test]
fn a_pass_with_checks_that_were_skipped_or_not_known_is_only_partly_supported() {
    let pass = statements("All tests pass.").remove(0);
    let checks = [
        counted("unit", Ended::Green, Currency::Current),
        counted("docs", Ended::Skipped, Currency::Current),
        counted("go test", Ended::NoCode, Currency::Current),
        counted("npm test", Ended::Stopped, Currency::Current),
    ];
    assert_eq!(judge(&pass, &checks), Verdict::Partly { passed: vec!["unit".into()], others: 3 });
}

#[test]
fn checks_that_ended_without_a_told_code_or_were_skipped_do_not_support_a_pass() {
    let pass = statements("All tests pass.").remove(0);
    for ended in [Ended::NoCode, Ended::Skipped, Ended::Stopped, Ended::Running, Ended::Waiting, Ended::Unsaid] {
        assert_eq!(judge(&pass, &[counted("one", ended, Currency::Current)]), Verdict::Unsupported, "{ended:?}");
    }
}

#[test]
fn a_pass_from_before_a_later_edit_or_another_commit_is_outdated_and_not_support() {
    let pass = statements("All tests pass.").remove(0);
    for currency in [Currency::AfterEdit, Currency::OtherRevision { was: "old".into() }, Currency::Changed, Currency::Unplaced] {
        assert_eq!(judge(&pass, &[counted("one", Ended::Zero, currency.clone())]), Verdict::Outdated, "{currency:?}");
    }
}

#[test]
fn a_failure_that_a_later_run_replaced_does_not_contradict_but_a_later_failure_does() {
    let pass = statements("All tests pass.").remove(0);
    let replaced = [counted("a", Ended::Code(1), Currency::Superseded), counted("a", Ended::Zero, Currency::Current)];
    assert_eq!(judge(&pass, &replaced), Verdict::Supported { by: vec!["a".into()] });
    let worse = [counted("a", Ended::Zero, Currency::Superseded), counted("a", Ended::Code(1), Currency::Current)];
    assert_eq!(judge(&pass, &worse), Verdict::Contradicted { by: vec!["a".into()] });
}

#[test]
fn a_claim_of_no_run_is_only_noted_and_never_a_check() {
    let not_run = statements("I did not run the tests.").remove(0);
    assert_eq!(judge(&not_run, &[]), Verdict::Noted);
    assert_eq!(judge(&not_run, &[counted("a", Ended::Zero, Currency::Current)]), Verdict::Noted);
    assert_eq!(tally(&[]), Tally::default(), "what was said adds nothing to what was seen");
}

#[test]
fn claims_come_with_what_the_checks_make_of_each() {
    let checks = [counted("cargo test", Ended::Code(1), Currency::Current)];
    let found = claims("Changed two files. All tests pass. I did not run the linter.", &checks);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].statement.said, Said::Passed);
    assert_eq!(found[0].verdict, Verdict::Contradicted { by: vec!["cargo test".into()] });
    assert_eq!(found[1].verdict, Verdict::Noted);
}

#[test]
fn the_names_in_a_verdict_are_bounded() {
    let pass = statements("All tests pass.").remove(0);
    let checks: Vec<Check> = (0..20).map(|at| counted(&format!("check {at}"), Ended::Zero, Currency::Current)).collect();
    match judge(&pass, &checks) {
        Verdict::Supported { by } => assert_eq!(by.len(), claim::MOST_BY),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_claim_and_its_verdict_serialize_and_read_back() {
    let found = claims("All tests pass.", &[counted("a", Ended::Zero, Currency::Current)]);
    let text = serde_json::to_string(&found).unwrap();
    let back: Vec<Claim> = serde_json::from_str(&text).unwrap();
    assert_eq!(back, found);
}

#[test]
fn uncertainty_questions_and_word_fragments_are_not_completed_checks() {
    for sentence in ["Тесты не запускались?", "Сборка прошла частично", "Проверки в прошлом месяце", "Tests passed with skipped cases", "not runnable"] {
        assert!(said(sentence).is_empty(), "{sentence}");
    }
}

#[test]
fn a_new_build_cannot_refresh_an_older_suite() {
    let checks = [counted("suite", Ended::Failed, Currency::AfterEdit), counted("build", Ended::Zero, Currency::Current)];
    let report = claims("All checks passed.", &checks);
    assert!(matches!(report[0].verdict, Verdict::Partly { others: 1, .. }));
}

#[test]
fn lint_alone_neither_confirms_nor_contradicts_a_test_report() {
    for ended in [Ended::Zero, Ended::Failed] {
        let checks = [counted("cargo clippy", ended, Currency::Current)];
        for sentence in ["Тесты прошли.", "The tests passed."] {
            assert_eq!(claims(sentence, &checks)[0].verdict, Verdict::Unsupported);
        }
    }
}
