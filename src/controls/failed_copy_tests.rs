//! Copy what a failed block says (b3394). A place that failed has its reason under its sentence, cut to its first line (`reason_line`): the rest of what the program said (the lines
//! that name the file, the host, the command) is what a person looks something up by or sends on, and it was out of reach. One `Copy` beside the reason copies the sentence of the block
//! and everything that the program said, with the secrets taken out of it as every report is (`report::redact`).

use super::*;

const KEY: &str = "sk-proj-0123456789abcdefghijklmnop";

#[test]
fn what_the_copy_beside_the_reason_of_a_failed_block_puts_on_the_clipboard() {
    let said = format!(
        "fatal: unable to access 'https://me:hunter2@git.example.com/work.git/': 407\n  at fetch (git.js:12)\nAuthorization: Bearer abcdef0123456789abcdef\nAPI_KEY={KEY}"
    );
    let why = Why::said(&said, "Menlo");
    let copied = why.copy_text("The changes did not load").expect("what a program said can be copied");
    assert!(copied.starts_with("The changes did not load\n"), "the sentence of the block comes first: {copied}");
    assert!(copied.contains("fatal: unable to access"), "the first line, which the block shows: {copied}");
    assert!(copied.contains("at fetch (git.js:12)"), "the rest of what was said, which the block does not show: {copied}");
    for secret in ["hunter2", "abcdef0123456789abcdef", KEY] {
        assert!(!copied.contains(secret), "{secret} was copied: {copied}");
    }
    // The window's own words are no program's: there is nothing more in them to copy than the line says.
    assert_eq!(Why::plain("Install Git, then try again").copy_text("The changes did not load"), None);
    // What a program did not say is nothing to copy either (the line says that it said nothing).
    assert_eq!(Why::said("  \n", "Menlo").copy_text("The changes did not load"), None);
}
