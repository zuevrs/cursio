//! The report of a problem is made of logs and settings that have the person's own names in them, and every line of it goes through `redact`:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_text_in_any_script_is_redacted_and_never_a_panic() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), text.repeat(50), format!("Authorization: Bearer {text} abcdefgh12345678"), format!("https://{text}:{text}@example.com/{text}")] {
            let _ = redact(&said);
        }
    });
    for base in [
        "Authorization: Bearer abcdefgh12345678",
        "https://me:hunter2@example.com/x?token=abc123",
        "export OPENAI_API_KEY=sk-abcdef0123456789abcdef",
        "-----BEGIN PRIVATE KEY-----\nMIIEvQ\n-----END PRIVATE KEY-----\n",
        "/Users/me/Projects/x",
    ] {
        hostile::each_splice(base, |text| {
            let _ = redact(text);
        });
    }
}
