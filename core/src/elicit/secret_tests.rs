//! What an agent asks for that is a secret (`build151`, t2, b871): the agent's own flag, or the words of the question, make the line of text a
//! secret one; a choice, a number and an ordinary line of text are not.

use super::*;

/// The form of one field of text, as an agent sends it.
fn one_line(field: Value, message: &str) -> Value {
    json!({"mode": "form", "message": message, "requestedSchema": {"type": "object", "properties": {"value": field}}})
}

fn secret_of(params: &Value) -> bool {
    form_of(params).expect("a form").fields[0].secret
}

#[test]
fn the_words_of_a_question_that_asks_for_a_secret_say_so() {
    for words in [
        "GitHub token",
        "Enter your password",
        "Paste the API key",
        "api_key",
        "Client secret",
        "Your passphrase",
        "Enter the verification code",
        "Paste the login code",
        "2FA code",
        "One-time code",
        "Enter the 6-digit code",
        "Enter the code",
        "code",
        "Credentials",
        "ENTER YOUR TOKEN",
        "Private key",
    ] {
        assert!(says_secret(words), "{words:?} asks for a secret");
    }
}

#[test]
fn the_words_of_a_question_that_asks_for_nothing_secret_do_not() {
    for words in [
        "Commit message",
        "Folder name",
        "Which code style do you prefer?",
        "Paste the code you want reviewed",
        "Describe the change",
        "What is the key of the map?",
        "Keyboard layout",
        "Number of retries",
        "Enter the name of the branch",
        "",
    ] {
        assert!(!says_secret(words), "{words:?} asks for nothing secret");
    }
}

#[test]
fn the_agents_own_flag_makes_a_line_secret_whatever_its_words_are() {
    for flag in [
        json!({"type": "string", "title": "Value", "writeOnly": true}),
        json!({"type": "string", "title": "Value", "format": "password"}),
        json!({"type": "string", "title": "Value", "format": "Password"}),
        json!({"type": "string", "title": "Value", "secret": true}),
        json!({"type": "string", "title": "Value", "sensitive": true}),
        json!({"type": "string", "title": "Value", "isSecret": true}),
        json!({"type": "string", "title": "Value", "x-secret": true}),
    ] {
        assert!(secret_of(&one_line(flag.clone(), "Please give me a value")), "{flag}");
    }
    for plain in [
        json!({"type": "string", "title": "Value"}),
        json!({"type": "string", "title": "Value", "writeOnly": false}),
        json!({"type": "string", "title": "Value", "format": "email"}),
        json!({"type": "string", "title": "Value", "secret": "yes"}),
    ] {
        assert!(!secret_of(&one_line(plain.clone(), "Please give me a value")), "{plain}");
    }
}

#[test]
fn the_words_of_the_field_or_of_its_description_make_a_line_secret() {
    assert!(secret_of(&one_line(json!({"type": "string", "title": "GitHub token"}), "Sign in")));
    assert!(secret_of(&one_line(json!({"type": "string", "title": "Value", "description": "Your API token from the settings page"}), "Sign in")));
    assert!(!secret_of(&one_line(json!({"type": "string", "title": "Commit message"}), "Sign in to continue")));
}

#[test]
fn a_form_of_one_field_with_no_words_of_its_own_is_asked_by_what_the_form_says() {
    // `asking` puts the form's message in the place of a field that has no title: the secret is in the message.
    assert!(secret_of(&one_line(json!({"type": "string"}), "Enter your GitHub token")));
    assert!(!secret_of(&one_line(json!({"type": "string"}), "What should the file be called?")));
    // A field that has words of its own is asked by them, and the message does not make it a secret.
    assert!(!secret_of(&one_line(json!({"type": "string", "title": "File name"}), "Enter your GitHub token before you go on")));
}

#[test]
fn only_a_line_of_text_can_be_a_secret_not_a_choice_a_number_or_a_yes() {
    let choice = one_line(json!({"type": "string", "title": "Which token?", "enum": ["a", "b"]}), "Pick");
    assert!(!secret_of(&choice), "a choice among rows is no secret");
    let number = one_line(json!({"type": "integer", "title": "Token limit"}), "How many?");
    assert!(!secret_of(&number), "a number is no secret");
    let yes = one_line(json!({"type": "boolean", "title": "Use the token?", "writeOnly": true}), "Use it?");
    assert!(!secret_of(&yes), "a yes or a no is no secret");
}

#[test]
fn what_the_form_of_two_fields_says_is_read_for_each_field() {
    let params = json!({"mode": "form", "message": "Set up", "requestedSchema": {"type": "object", "properties": {
        "a_name": {"type": "string", "title": "Name"},
        "b_token": {"type": "string", "title": "Access token"},
    }}});
    let form = form_of(&params).expect("a form");
    assert_eq!(form.fields.iter().map(|field| (field.key.as_str(), field.secret)).collect::<Vec<_>>(), [("a_name", false), ("b_token", true)]);
}
