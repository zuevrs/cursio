//! The rules of an agent's own `permissions` table as the page lists them one by one (`agent_sheet::permissions`): what each answers, the words that are safe to show, and the secret that is
//! never one of them. The home is a throwaway one; no test reads the files of whoever runs it.

use super::permissions::{permissions_of, rule_words, Answer, MOST_RULES};
use super::test_home::TestHome as Home;
use super::*;
use serde_json::{json, Value};

const SECRET: &str = "FAKE-SECRET-VALUE-0003";

#[test]
fn a_rule_that_names_a_file_or_a_site_is_told_as_it_is_written_unless_it_carries_a_key_or_a_password() {
    for (rule, told) in [
        ("Read(./.env)", ("Read(./.env)", false)),
        ("Edit(src/**)", ("Edit(src/**)", false)),
        ("Write(~/notes/today.md)", ("Write(~/notes/today.md)", false)),
        ("WebFetch(domain:example.com)", ("WebFetch(domain:example.com)", false)),
        ("Read(*)", ("Read(*)", false)),
        ("mcp__github__get_issue", ("mcp__github__get_issue", false)),
        ("mcp__github__get_issue(*)", ("mcp__github__get_issue(*)", false)),
        ("WebFetch", ("WebFetch", false)),
        // Cursor Agent's rule for a server's tool names the server and the tool, and is told as written unless it carries a key.
        ("Mcp(github:create_issue)", ("Mcp(github:create_issue)", false)),
        ("Mcp(github:get?token=abc)", ("Mcp(\u{2026})", true)),
        // An address with a password in front of its host, or a key in its query, is left out.
        ("WebFetch(https://user:pw@example.com/x)", ("WebFetch(\u{2026})", true)),
        ("WebFetch(https://example.com/x?token=abc)", ("WebFetch(\u{2026})", true)),
        ("Read(a\nb)", ("Read(\u{2026})", true)),
    ] {
        assert_eq!(rule_words(rule), (told.0.to_string(), told.1), "{rule:?}");
    }
}

#[test]
fn a_command_rule_is_told_by_its_plain_words_and_never_by_what_follows_the_first_word_that_is_not_plain() {
    for (rule, told) in [
        ("Bash(ls:*)", ("Bash(ls:*)", false)),
        ("Bash(git status:*)", ("Bash(git status:*)", false)),
        ("Bash(npm run test:*)", ("Bash(npm run test:*)", false)),
        ("Bash(rm -rf node_modules)", ("Bash(rm -rf node_modules)", false)),
        ("Bash(python3 -m pytest:*)", ("Bash(python3 -m pytest:*)", false)),
        ("Bash(./scripts/test.sh)", ("Bash(./scripts/test.sh)", false)),
        ("Shell(ls)", ("Shell(ls)", false)),
        ("Bash()", ("Bash()", false)),
        // The first word that is not plain ends what is shown, and the rest of the command is left out.
        ("Bash(git commit -m \"wip\":*)", ("Bash(git commit -m \u{2026})", true)),
        ("Bash(curl -H Authorization:*)", ("Bash(curl \u{2026})", true)),
        ("Bash(API_KEY=abc npm run build:*)", ("Bash(\u{2026})", true)),
        ("Bash(curl https://user:pw@example.com/x)", ("Bash(curl \u{2026})", true)),
        ("Bash(echo ghp_AbC123xyz)", ("Bash(echo \u{2026})", true)),
        ("Bash(mysql -psecret1234)", ("Bash(mysql \u{2026})", true)),
        ("Bash(echo abcdefghijklmnopqrstuvwxyzabcd)", ("Bash(echo \u{2026})", true)),
        ("Bash(echo 0123456789abcdef)", ("Bash(echo \u{2026})", true)),
        ("Frob(do-it TOKEN)", ("Frob(do-it \u{2026})", true)),
        // Plain words of a long command are shown up to eight, and it says there is more.
        ("Bash(a b c d e f g h i j)", ("Bash(a b c d e f g h \u{2026})", true)),
    ] {
        assert_eq!(rule_words(rule), (told.0.to_string(), told.1), "{rule:?}");
    }
}

#[test]
fn a_rule_that_cannot_be_taken_apart_is_told_as_the_mark_for_what_is_left_out_and_no_more() {
    for (rule, told) in [("", ("\u{2026}", true)), ("(ls)", ("\u{2026}", true)), ("has space", ("\u{2026}", true)), ("Bash(ls", ("Bash(\u{2026})", true)), ("Bash(rm -rf", ("Bash(\u{2026})", true))] {
        assert_eq!(rule_words(rule), (told.0.to_string(), told.1), "{rule:?}");
    }
    let long = format!("Read({})", "a/".repeat(80));
    let (said, reduced) = rule_words(&long);
    assert!(!reduced && said.chars().count() <= MAX_SHOWN + 1 && said.ends_with('\u{2026}'), "a path is cut to what a line holds: {said}");
}

#[test]
fn the_table_of_a_file_is_listed_allow_then_ask_then_deny_and_what_is_past_the_most_is_counted() {
    // 38 rules to allow, one to ask about and three to deny: 42 rules, and the entries that are no rule (a number, a null, a table) are not counted.
    let mut allow: Vec<Value> = (0..MOST_RULES - 2).map(|n| json!(format!("Bash(tool{} run:*)", n % 3))).collect();
    allow.extend([json!(7), json!(null), json!({ "not": "a rule" })]);
    let table = json!({
        "defaultMode": "plan",
        "deny": ["Bash(rm:*)", "Read(./.env)", "Read(./.secrets)"],
        "ask": ["Bash(git push:*)"],
        "allow": allow,
    });
    let (listed, more) = permissions_of(&table);
    assert_eq!(listed.len(), MOST_RULES, "the first {MOST_RULES} are listed");
    assert_eq!(more, 2, "the two rules past them are counted");
    assert!(listed[..MOST_RULES - 2].iter().all(|rule| rule.answer == Answer::Allow), "the allow list is first");
    assert_eq!((listed[MOST_RULES - 2].answer, listed[MOST_RULES - 2].rule.as_str()), (Answer::Ask, "Bash(git push:*)"));
    assert_eq!((listed[MOST_RULES - 1].answer, listed[MOST_RULES - 1].rule.as_str()), (Answer::Deny, "Bash(rm:*)"));
    assert_eq!(permissions_of(&json!({ "allow": "Bash(ls:*)" })), (Vec::new(), 0), "a list that is not a list holds no rule");
    assert_eq!(permissions_of(&json!(["Bash(ls:*)"])), (Vec::new(), 0));
}

#[test]
fn claude_code_lists_its_rules_one_by_one_and_the_sandbox_where_its_file_sets_it_and_a_secret_in_a_rule_never_reaches_a_fact() {
    let home = Home::new("rules-claude");
    home.json(
        ".claude/settings.json",
        &json!({
            "permissions": { "allow": ["Bash(ls:*)", format!("Bash(curl -H {SECRET}:*)")], "ask": ["Bash(git push:*)"], "deny": ["Read(./.env)"] },
            "sandbox": { "enabled": true },
        }),
    );
    let facts = home.facts(VendorId::Claude);
    let told: Vec<(Answer, &str, bool)> = facts.permissions.iter().map(|rule| (rule.answer, rule.rule.as_str(), rule.reduced)).collect();
    assert_eq!(
        told,
        [
            (Answer::Allow, "Bash(ls:*)", false),
            (Answer::Allow, "Bash(curl \u{2026})", true),
            (Answer::Ask, "Bash(git push:*)", false),
            (Answer::Deny, "Read(./.env)", false)
        ]
    );
    assert_eq!(facts.permissions_more, 0);
    assert_eq!(facts.settings.iter().find(|setting| setting.key.id == "sandbox").and_then(|setting| setting.shown.as_deref()), Some("On"));
    assert!(!format!("{facts:?}").contains("FAKE-SECRET"), "the secret in a rule stays in the file: {facts:?}");

    // A file that sets neither says nothing of either: no rule, and the sandbox is not set.
    let bare = Home::new("rules-claude-bare");
    bare.json(".claude/settings.json", &json!({ "model": "opus" }));
    let facts = bare.facts(VendorId::Claude);
    assert!(facts.permissions.is_empty() && facts.permissions_more == 0);
    assert_eq!(facts.settings.iter().find(|setting| setting.key.id == "sandbox").map(|setting| setting.shown.clone()), Some(None));
    // A file that cannot be read lists nothing, as it counts nothing.
    let broken = Home::new("rules-claude-broken");
    broken.write(".claude/settings.json", "{ \"permissions\": { \"allow\": [\"Bash(ls:*)\" ");
    assert!(broken.facts(VendorId::Claude).permissions.is_empty());
}

#[test]
fn cursor_agent_lists_the_rules_of_its_own_table_in_the_same_words_and_an_agent_without_such_a_key_lists_none() {
    let home = Home::new("rules-cursor");
    home.json(".cursor/cli-config.json", &json!({ "permissions": { "allow": ["Shell(ls)", "Read(*)", "Write(src/**)"], "deny": [] }, "authInfo": { "accessToken": SECRET } }));
    let facts = home.facts(VendorId::Cursor);
    let told: Vec<(&str, &str)> = facts.permissions.iter().map(|rule| (rule.answer.name(), rule.rule.as_str())).collect();
    assert_eq!(told, [("allow", "Shell(ls)"), ("allow", "Read(*)"), ("allow", "Write(src/**)")]);
    assert!(!format!("{facts:?}").contains("FAKE-SECRET"));
    assert!(home.facts(VendorId::Codex).permissions.is_empty(), "Codex has no key of rules: its own screen lists them");
}
