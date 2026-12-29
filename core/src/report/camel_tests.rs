//! A field that holds a secret is known by its name, whether the words of the name are set apart by a mark (`bot_token`) or only by capitals
//! (`botToken`, which a program that writes JSON gives it).

use super::*;

#[test]
fn a_field_with_the_name_of_a_secret_loses_its_value_whether_its_words_are_set_apart_by_capitals_or_by_marks() {
    for name in [
        "botToken", "authToken", "sessionToken", "BearerToken", "dbPassword", "adminPassword", "webhookSecret", "signingSecret", "secretKey", "privateKey",
        "accessKey", "encryptionKey", "masterKey", "licenseKey", "clientKey",
    ] {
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
fn a_name_that_only_has_the_letters_of_a_word_of_a_secret_in_it_is_not_taken_for_a_secret() {
    for text in [
        "maxTokens = 'many'", "authMethods = 'none'", "tokenizer = 'bpe'", "monkey = 'banana-1234'", "hotkey = 'cmd-k'", "passwordless = 'yes'",
        "secretary = 'someone'", "turkey: 'bird'", "keyboard = 'us'",
    ] {
        assert_eq!(redact(text), text, "{text}");
    }
}
