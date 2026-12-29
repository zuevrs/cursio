//! A list or an object after the name of a secret (`"credentials": {"user": "me", "pass": "x"}`) is the value of that name: it is taken out up to the bracket that closes it, and
//! what is inside it is not read as fields of its own, since a name in it that says nothing (`pass`) would leave its value in the report.

use super::*;

#[test]
fn a_list_or_an_object_that_a_secret_name_holds_is_taken_out_whole_up_to_its_closing_bracket() {
    for (said, want, secret) in [
        (r#"{"credentials": {"user": "me", "pass": "hunter2"}, "region": "eu"}"#, r#"{"credentials": <removed>, "region": "eu"}"#, "hunter2"),
        (r#"api_token = ["a1b2c3", "d4e5f6"] next = 1"#, "api_token = <removed> next = 1", "d4e5f6"),
        // A bracket in a string and a pair in a pair do not end it early.
        (r#"password: {"a": ["x]", {"b": "}"}], "c": "tail-secret"} after"#, "password: <removed> after", "tail-secret"),
        ("{\n  \"credentials\": {\n    \"user\": \"me\",\n    \"pass\": \"hunter2\"\n  },\n  \"name\": \"x\"\n}", "{\n  \"credentials\": <removed>,\n  \"name\": \"x\"\n}", "hunter2"),
        ("auth = {'user': 'me', 'pass': 'hunter2'} done", "auth = <removed> done", "hunter2"),
        (r#"password: ("a1", "b2-secret") rest"#, "password: <removed> rest", "b2-secret"),
        // A value that was cut before its bracket closed has nothing after it that can be told from it.
        (r#"{"credentials": {"user": "me", "pass": "hunter2"#, r#"{"credentials": <removed>"#, "hunter2"),
        (r#""token": []"#, r#""token": <removed>"#, "[]"),
    ] {
        let once = redact(said);
        assert_eq!(once, want, "{said}");
        assert!(!once.contains(secret), "{secret} is left in {once}");
        assert_eq!(redact(&once), once, "taking them out twice is taking them out once: {said}");
    }
}

#[test]
fn what_a_name_that_is_no_secret_holds_in_brackets_stays_and_so_does_a_list_of_keys_that_are_shortcuts() {
    for text in [r#"{"user": {"name": "me", "pass": "x"}}"#, r#"key = ["ctrl-a", "ctrl-b"]"#, r#"names = ["a", "b"]"#, r#"{"token": "<removed>", "list": [1, 2]}"#] {
        assert_eq!(redact(text), text, "{text}");
    }
}
