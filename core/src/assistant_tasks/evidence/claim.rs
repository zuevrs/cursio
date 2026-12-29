//! What an assistant says of its checks, kept apart from the checks, and set beside them.
//!
//! The words are read for two kinds of claim and no more: that checks passed, and that they were not run. A sentence is a claim only when it says so as something that happened: a sentence that says a
//! check did not pass, asks for one, or says that one should or will pass is none. What is found is a `Statement`, and a statement is never counted as a check. A claim that checks passed is set
//! against the checks that were seen, and it comes out supported only where a check that was seen says so.

use super::check::{Check, Currency, Outcome, tally};
use super::*;

/// The most statements that one report is read for, and the most bytes of it that are read.
pub const MOST_STATEMENTS: usize = 8;
pub const MOST_READ: usize = 4000;
/// The most characters of a statement that are kept.
pub const MOST_SENTENCE: usize = 200;
/// The most check names that a verdict names.
pub const MOST_BY: usize = 5;

/// What was said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Said {
    /// That checks passed.
    Passed,
    /// That checks were not run.
    NotRun,
}

/// One claim of an assistant, as a sentence of its report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statement {
    pub said: Said,
    /// The sentence, in one line, cut to a bound and taken through the privacy rules of a report.
    pub text: String,
}

/// What the checks that were seen make of a claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum Verdict {
    /// A check that counts passed, and no check that counts is anything but a pass.
    Supported { by: Vec<String> },
    /// Some checks passed and others that count did not: skipped, not run or not known.
    Partly { passed: Vec<String>, others: usize },
    /// A check that counts failed.
    Contradicted { by: Vec<String> },
    /// No check that was seen says so: none was seen, or none came to a pass.
    Unsupported,
    /// Checks were seen, and every one is older than the files.
    Outdated,
    /// A claim that is only noted: it is not one that checks can show to be true or false.
    Noted,
}

/// A claim and what the checks make of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub statement: Statement,
    pub verdict: Verdict,
}

/// What is named in a sentence that says checks passed: whole words, and the stems of a Russian word.
const NOUNS: &[&str] = &[
    "test", "tests", "suite", "suites", "check", "checks", "build", "builds", "lint", "linter", "clippy", "typecheck", "tsc", "compile", "compiles", "ci", "pipeline", "pytest", "jest", "vitest", "cargo", "npm",
    "specs",
];
const NOUN_STEMS: &[&str] = &["тест", "провер", "сборк", "линт", "компил"];

/// What is said of them when they passed.
const SUCCESS: &[&str] = &["pass", "passes", "passed", "passing", "green", "succeeds", "succeeded", "success", "successful", "successfully", "clean", "ok", "okay", "прошёл", "прошел", "прошли", "прошла", "прошло"];
const SUCCESS_STEMS: &[&str] = &["проходят", "проходит", "пройден", "зелен", "зелён", "успешн"];

/// Words that make a sentence no claim of what happened: it says the opposite, or asks, or looks ahead.
const NOT_A_CLAIM: &[&str] = &[
    "not", "never", "cannot", "unable", "if", "should", "would", "will", "need", "needs", "please", "once", "until", "when", "whether", "might", "maybe", "hopefully", "before", "после", "не", "если", "нужно", "надо",
    "должен", "должны", "проверь", "убедись", "упал", "упали", "бы",
];
const NOT_A_CLAIM_STEMS: &[&str] = &["провал", "сломан", "пропущ", "частич", "skip", "partial", "pending"];

/// How an assistant says that checks were not run, after "n't" is read as "not".
const NOT_RUN: &[&str] = &[
    "did not run", "not run", "have not run", "has not run", "could not run", "unable to run", "no tests were run", "tests were not run", "without running", "did not test", "have not tested", "not tested",
    "did not execute", "не запуск", "не прогон", "не удалось запустить", "не проверял", "без запуска",
];

fn words_of(lowered: &str) -> Vec<&str> {
    lowered.split(|one: char| !(one.is_alphanumeric() || one == '_')).filter(|word| !word.is_empty()).collect()
}

fn is_a(word: &str, whole: &[&str], stems: &[&str]) -> bool {
    whole.contains(&word) || stems.iter().any(|stem| word.starts_with(stem))
}

/// Whether the sentence takes back, asks or looks ahead: a word of NOT_A_CLAIM, or a failure that is not "no failures".
fn takes_back(words: &[&str]) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        if word.starts_with("fail") {
            let before = at.checked_sub(1).map(|before| words[before]);
            return !matches!(before, Some("no" | "zero" | "0" | "without"));
        }
        is_a(word, NOT_A_CLAIM, NOT_A_CLAIM_STEMS)
    })
}

/// What a sentence claims, if it claims anything.
fn claim_of(sentence: &str) -> Option<Said> {
    let lowered = sentence.to_lowercase().replace("n't", " not").replace("n’t", " not");
    if lowered.contains('?') {
        return None;
    }
    let words = words_of(&lowered);
    if NOT_RUN.iter().any(|phrase| {
        let phrase = words_of(phrase);
        let Some((&last, prefix)) = phrase.split_last() else { return false };
        words.windows(phrase.len()).any(|part| {
            let word = part[prefix.len()];
            part.starts_with(prefix) && (word == last || !last.is_ascii() && word.starts_with(last))
        })
    }) {
        return Some(Said::NotRun);
    }
    let says_pass = words.iter().any(|word| is_a(word, SUCCESS, SUCCESS_STEMS)) || lowered.contains("no failures") || lowered.contains("no errors") || lowered.contains("all good");
    (words.iter().any(|word| is_a(word, NOUNS, NOUN_STEMS)) && says_pass && !takes_back(&words)).then_some(Said::Passed)
}

/// The claims that a report makes, in the order it makes them: a claim of a pass where a sentence names what was run and says it passed and takes nothing back, and a claim of no run where one says in so
/// many words that nothing was run.
pub fn statements(report: &str) -> Vec<Statement> {
    let text = crate::graphemes::head_bytes(report, MOST_READ);
    let mut found = Vec::new();
    for sentence in text.split(['.', '!', '\n', ';']) {
        let sentence = sentence.trim();
        let Some(said) = claim_of(sentence) else { continue };
        found.push(Statement { said, text: super::shown(sentence, MOST_SENTENCE) });
        if found.len() >= MOST_STATEMENTS {
            break;
        }
    }
    found
}

/// The part of a report that is whole sentences. Where the words were cut (`Report::cut`) their end is a sentence that was not finished, and the piece of it may say the opposite of what the whole did
/// ("the unit suite passed but the integration tests", and then the cut), so the piece is not read for a claim. Words that were not cut are read to their end, with or without a full stop after the last.
pub fn complete(report: &str, cut: bool) -> &str {
    if !cut {
        return report;
    }
    // The marks that end a sentence are one byte each, so what is cut off begins at a character.
    match report.rfind(['.', '!', '\n', ';']) {
        Some(at) => &report[..at + 1],
        None => "",
    }
}

fn names(checks: &[&Check]) -> Vec<String> {
    checks.iter().take(MOST_BY).map(|check| check.seen.name.clone()).collect()
}

// A clean lint or compile alone cannot verify a claim about running tests.
// Keep opaque service names eligible: their workflow may be the suite.
fn unrelated_to_tests(name: &str) -> bool {
    let lower = name.to_lowercase();
    let words = words_of(&lower);
    let other = words.windows(2).any(|pair| matches!(pair, ["cargo" | "deno", "check"]))
        || words.iter().any(|word| matches!(*word, "build" | "compile" | "lint" | "clippy" | "typecheck" | "tsc" | "fmt" | "eslint" | "ruff" | "mypy"));
    other && !words.iter().any(|word| matches!(*word, "test" | "tests" | "unit" | "pytest" | "jest" | "vitest" | "integration" | "suite"))
}

/// What the checks make of a claim that checks passed. Only a check that counts speaks: one that a later check of its name replaced, or that is older than the files, does not.
pub fn judge(statement: &Statement, checks: &[Check]) -> Verdict {
    if statement.said == Said::NotRun {
        return Verdict::Noted;
    }
    let lowered = statement.text.to_lowercase();
    let tests = words_of(&lowered).iter().any(|word| matches!(*word, "test" | "tests" | "pytest" | "vitest" | "jest") || word.starts_with("тест"));
    let counting: Vec<&Check> = checks.iter().filter(|check| {
        check.currency == Currency::Current && !(tests && unrelated_to_tests(&check.seen.name))
    }).collect();
    let passed: Vec<&Check> = counting.iter().copied().filter(|check| check.outcome == Outcome::Passed).collect();
    let failed: Vec<&Check> = counting.iter().copied().filter(|check| check.outcome == Outcome::Failed).collect();
    // A rerun replaces its predecessor. A different check from the old
    // snapshot still leaves part of an aggregate claim unverified.
    let others = counting.len() - passed.len() - failed.len() + tally(checks).stale;
    if !failed.is_empty() {
        return Verdict::Contradicted { by: names(&failed) };
    }
    if !passed.is_empty() && others == 0 {
        return Verdict::Supported { by: names(&passed) };
    }
    if !passed.is_empty() {
        return Verdict::Partly { passed: names(&passed), others };
    }
    if counting.is_empty() && tally(checks).stale > 0 {
        return Verdict::Outdated;
    }
    Verdict::Unsupported
}

/// Each claim of the report with what the checks make of it.
pub fn claims(report: &str, checks: &[Check]) -> Vec<Claim> {
    statements(report).into_iter().map(|statement| Claim { verdict: judge(&statement, checks), statement }).collect()
}
