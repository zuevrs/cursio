//! The names of secrets that the list of whole words and endings did not have: the plural of a name that it had (`tokens`), the other words for a password (`passcode`, `sshpass`), and
//! `pass`, which is a word of paths and of English and is a password only where a flag spells it (`--pass x`) or a variable of the environment does (`DB_PASS=x`).

use super::*;

#[test]
fn the_plural_of_a_name_of_a_secret_and_the_other_words_for_a_password_lose_their_value() {
    for name in ["tokens", "secrets", "passwords", "passphrases", "passcode", "passcodes", "sshpass", "SSHPASS", "api_tokens", "DB_PASSWORDS", "client-secrets"] {
        for (text, left) in [
            (format!("{{\"{name}\": \"value-1234\", \"after\": 1}}"), format!("{{\"{name}\": \"{GONE}\", \"after\": 1}}")),
            (format!("{name} = 'value-1234'"), format!("{name} = '{GONE}'")),
            (format!("set {name}=value-1234 now"), format!("set {name}={GONE} now")),
        ] {
            assert_eq!(redact(&text), left, "{name}");
        }
    }
}

#[test]
fn pass_is_a_password_where_a_flag_spells_it_or_a_variable_of_the_environment_does() {
    for (text, left) in [
        ("curl --pass hunter2 host".to_string(), format!("curl --pass {GONE} host")),
        ("tool --pass=hunter2 --other 1".to_string(), format!("tool --pass={GONE} --other 1")),
        ("tool --db-pass hunter2".to_string(), format!("tool --db-pass {GONE}")),
        ("PASS=hunter2 ./run".to_string(), format!("PASS={GONE} ./run")),
        ("DB_PASS=hunter2 ./run".to_string(), format!("DB_PASS={GONE} ./run")),
        ("set MYSQL_PASS=hunter2".to_string(), format!("set MYSQL_PASS={GONE}")),
    ] {
        assert_eq!(redact(&text), left, "{text}");
    }
}

#[test]
fn pass_that_is_not_spelled_by_a_flag_or_a_variable_is_the_word_that_it_is_and_the_report_keeps_it() {
    for text in [
        // An option that counts (a value that is a number or another flag is never a secret), and the words that have `pass` in them.
        "--pass 2",
        "--pass --verbose",
        "--pass-through all",
        "--bypass hunter2",
        "pass = 'through'",
        "pass: ok",
        "pass_count = 'many'",
        "bypass = 'yes'",
        "passes = 'three'",
        "PASS_COUNT=many",
        // What a test run prints in capitals, and a name of a field that says nothing (`masked_values_tests`).
        "PASS: tests/login.rs",
        r#"{"user": {"name": "me", "pass": "x"}}"#,
        "Pass=quiet",
    ] {
        assert_eq!(redact(text), text, "{text}");
    }
}
