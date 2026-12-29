//! What a restart makes of an agent's start line under each of the three rules (`restart_words`). The facts of every card are walked row by row, and the rule is held to its promises: it only
//! takes words away, a word that widens the agent is never brought back by `safe` or `plain`, and `same` is every word of the line.

use super::restart_words::{Class, Resumed, Rule, Takes, Word, resume_words, shell_words_on};
use super::{VendorId, VendorSpec, power::Level};

fn cards() -> Vec<&'static VendorSpec> {
    super::all().iter().map(|vendor| vendor.spec()).collect()
}

fn owned(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| part.to_string()).collect()
}

fn under(vendor: VendorId, rule: Rule, parts: &[&str]) -> Resumed {
    resume_words(vendor.spec(), rule, &owned(parts))
}

/// The words that a person types for a row: its flag, and a value where it takes one (the value that the row names, or for `key=*` a value for the key, or any word).
fn typed(row: &Word) -> Vec<String> {
    let value = match row.value {
        Some(wanted) => wanted.strip_suffix('*').map_or_else(|| wanted.to_string(), |key| format!("{key}x")),
        None => "x".to_string(),
    };
    match row.takes {
        Takes::Nothing => owned(&[row.flag]),
        Takes::One | Takes::Optional | Takes::Many => vec![row.flag.to_string(), value],
    }
}

/// Whether every word of `out` is a word of `line`, in the order the line had them, each used once.
fn is_made_of(out: &[String], line: &[String]) -> bool {
    let mut from = 0;
    out.iter().all(|word| match line[from..].iter().position(|given| given == word) {
        Some(at) => {
            from += at + 1;
            true
        }
        None => false,
    })
}

/// A short stream of numbers that is the same on every run: the tests need no other source of chance.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

#[test]
fn every_row_of_every_card_is_kept_or_left_out_by_its_class_under_each_rule() {
    for card in cards() {
        for row in card.restart_words {
            let line = typed(row);
            let what = format!("{} {line:?} ({:?})", card.key, row.class);
            let same = resume_words(card, Rule::Same, &line);
            assert_eq!(same.words, line, "{what}: `same` is every word");
            assert!(same.left_out.is_empty(), "{what}: `same` leaves nothing out");
            let (in_safe, in_plain) = match row.class {
                Class::Power | Class::Session | Class::First => (false, false),
                Class::Neutral => (true, false),
                Class::Holds => (true, true),
            };
            let named = if row.class == Class::Power { owned(&[row.flag]) } else { Vec::new() };
            let safe = resume_words(card, Rule::Safe, &line);
            assert_eq!(safe.words, if in_safe { line.clone() } else { Vec::new() }, "{what}: under `safe`");
            assert_eq!(safe.left_out, named, "{what}: what `safe` says it left out");
            let plain = resume_words(card, Rule::Plain, &line);
            assert_eq!(plain.words, if in_plain { line.clone() } else { Vec::new() }, "{what}: under `plain`");
            assert_eq!(plain.left_out, named, "{what}: what `plain` says it left out");
        }
    }
}

#[test]
fn a_word_that_the_card_calls_power_is_never_kept_by_safe_or_plain_in_any_company() {
    for card in cards() {
        let power: Vec<Vec<String>> = card.restart_words.iter().filter(|row| row.class == Class::Power).map(typed).collect();
        let others: Vec<Vec<String>> = card.restart_words.iter().filter(|row| matches!(row.class, Class::Neutral | Class::Holds)).map(typed).collect();
        for word in &power {
            // Before, after and between words that are kept, and as the last word of a line.
            for rule in [Rule::Safe, Rule::Plain] {
                for with in others.iter().take(8) {
                    for line in [[with.clone(), word.clone()].concat(), [word.clone(), with.clone()].concat(), [with.clone(), word.clone(), with.clone()].concat()] {
                        let out = resume_words(card, rule, &line);
                        assert!(!out.words.windows(word.len()).any(|at| at == word.as_slice()), "{} {rule:?}: {word:?} came back from {line:?} as {:?}", card.key, out.words);
                        assert!(is_made_of(&out.words, &line), "{} {rule:?}: {:?} is not made of {line:?}", card.key, out.words);
                    }
                }
            }
        }
    }
}

#[test]
fn what_comes_back_is_made_of_the_words_it_was_given_and_nothing_widens_in_the_company_of_the_line() {
    // Lines of pieces that the facts name and pieces that nothing names; what each piece comes to is known by what it is, and the rule has to agree with the sum of them.
    #[derive(Clone)]
    enum Piece {
        Row(Vec<String>, Class),
        Unknown(Vec<String>),
        Message(String),
        Rest(Vec<String>),
    }
    for card in cards() {
        let rows: Vec<&Word> = card.restart_words.iter().filter(|row| matches!(row.takes, Takes::Nothing | Takes::One)).collect();
        if rows.is_empty() {
            continue;
        }
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15 ^ card.key.len() as u64);
        for _ in 0..300 {
            let mut pieces: Vec<Piece> = Vec::new();
            for _ in 0..1 + dice.below(7) {
                pieces.push(match dice.below(10) {
                    0..=5 => {
                        let row = rows[dice.below(rows.len())];
                        let mut words = typed(row);
                        // A flag with one value may also be given with the value joined to it.
                        if row.takes == Takes::One && row.flag.starts_with("--") && dice.below(3) == 0 {
                            let value = words.pop().unwrap_or_default();
                            words = vec![format!("{}={value}", row.flag)];
                        }
                        Piece::Row(words, row.class)
                    }
                    6 | 7 => Piece::Unknown(if dice.below(2) == 0 { owned(&["--no-such-flag-here"]) } else { owned(&["--no-such-flag-here", "word"]) }),
                    8 => Piece::Message("a message of the person's".to_string()),
                    _ => Piece::Rest(owned(&["--", "--model", "rest"])),
                });
            }
            let line: Vec<String> = pieces
                .iter()
                .flat_map(|piece| match piece {
                    Piece::Row(words, _) | Piece::Unknown(words) | Piece::Rest(words) => words.clone(),
                    Piece::Message(text) => vec![text.clone()],
                })
                .collect();
            for rule in [Rule::Safe, Rule::Plain] {
                let mut expected: Vec<String> = Vec::new();
                let mut named: Vec<String> = Vec::new();
                'pieces: for piece in &pieces {
                    match piece {
                        Piece::Row(words, class) => {
                            let kept = match rule {
                                Rule::Plain => *class == Class::Holds,
                                _ => matches!(class, Class::Neutral | Class::Holds),
                            };
                            if kept {
                                expected.extend(words.iter().cloned());
                            } else if *class == Class::Power {
                                let flag = words[0].split('=').next().unwrap_or_default().to_string();
                                if !named.contains(&flag) {
                                    named.push(flag);
                                }
                            }
                        }
                        Piece::Unknown(words) => {
                            if !named.contains(&words[0]) {
                                named.push(words[0].clone());
                            }
                        }
                        Piece::Message(_) => {}
                        Piece::Rest(_) => break 'pieces,
                    }
                }
                let out = resume_words(card, rule, &line);
                assert_eq!(out.words, expected, "{} {rule:?}: {line:?}", card.key);
                assert_eq!(out.left_out, named, "{} {rule:?}: what was said left out of {line:?}", card.key);
                assert!(is_made_of(&out.words, &line), "{} {rule:?}: every word out is a word in", card.key);
                // What comes back is a line that the rule would bring back whole.
                let again = resume_words(card, rule, &out.words);
                assert_eq!((again.words, again.left_out), (out.words.clone(), Vec::new()), "{} {rule:?}: what came back is kept as it is", card.key);
                // `plain` is made of what `safe` keeps, and `same` of everything.
                if rule == Rule::Plain {
                    assert!(is_made_of(&out.words, &resume_words(card, Rule::Safe, &line).words), "{}: `plain` keeps nothing that `safe` does not", card.key);
                }
                assert_eq!(resume_words(card, Rule::Same, &line).words, line, "{}: `same` is the line", card.key);
            }
        }
    }
}

#[test]
fn a_card_that_says_a_word_raises_the_agent_has_it_left_out_by_safe() {
    // The power table of the card and the facts of a restart are two writings of one fact: a word that the table says raises the agent must not be one that a restart keeps.
    for card in cards() {
        for word in card.power.words.iter().filter(|word| matches!(word.level, Level::Edits | Level::Full)) {
            for flag in word.flags {
                let line = match word.value {
                    Some(value) => owned(&[flag, value]),
                    None => owned(&[flag]),
                };
                let out = resume_words(card, Rule::Safe, &line);
                assert!(out.words.is_empty(), "{}: `{flag}` raises the agent ({}) and `safe` kept {:?}", card.key, word.why, out.words);
            }
        }
    }
}

#[test]
fn the_flags_that_a_card_uses_for_a_model_and_for_effort_are_kept_by_safe() {
    for card in cards() {
        let mut lines: Vec<Vec<String>> = Vec::new();
        if let Some(flag) = card.terminal_model_flag {
            lines.push(owned(&[flag, "some-model"]));
        }
        if let Some(effort) = &card.terminal_picks.effort {
            let level = effort.levels.first().copied().unwrap_or("high");
            lines.push(match effort.key {
                Some(key) => vec![effort.flag.to_string(), format!("{key}={level}")],
                None => vec![effort.flag.to_string(), level.to_string()],
            });
        }
        for line in lines {
            let out = resume_words(card, Rule::Safe, &line);
            assert_eq!(out.words, line, "{}: a model and its effort are what an agent comes back with", card.key);
            assert!(resume_words(card, Rule::Plain, &line).words.is_empty(), "{}: and `plain` is the session alone", card.key);
        }
    }
}

#[test]
fn a_flag_that_a_card_lists_as_typed_by_hand_is_kept_by_safe_or_named_as_left_out() {
    // They are the flags that came back with an agent after a restart of the server (`restore_flags`) whatever they did. Under `safe` one that nothing says is narrower than the agent is
    // (Codex's `--enable FEATURE`, which may switch on a capability) is left out, and the pane says so: none of them goes without a word.
    for card in cards() {
        for flag in card.terminal_picks.typed {
            let line = if flag.takes_value { owned(&[flag.flag, "x"]) } else { owned(&[flag.flag]) };
            let out = resume_words(card, Rule::Safe, &line);
            assert!(out.words == line || out.left_out == [flag.flag], "{}: `{}` is neither kept by `safe` nor named as left out: {out:?}", card.key, flag.flag);
        }
    }
}

#[test]
fn the_rows_of_one_flag_agree_on_what_it_takes_and_the_one_for_a_value_comes_first() {
    for card in cards() {
        for (at, row) in card.restart_words.iter().enumerate() {
            assert!(row.flag.starts_with('-') && !row.flag.contains(['=', ' ']), "{}: `{}` is a flag with no value in it", card.key, row.flag);
            let same_flag = || card.restart_words.iter().enumerate().filter(move |(_, other)| other.flag == row.flag);
            assert!(same_flag().all(|(_, other)| other.takes == row.takes), "{}: `{}` is taken one way by one row and another by the next", card.key, row.flag);
            for (later, other) in same_flag().filter(|(later, _)| *later > at) {
                let _ = later;
                // A row for any value shadows every row after it, and so does `key=*` the rows for that key.
                assert!(
                    !(row.value.is_none() && other.value.is_some()),
                    "{}: `{}` has a row for a value after the row for any value",
                    card.key,
                    row.flag
                );
                if let (Some(wide), Some(narrow)) = (row.value.and_then(|value| value.strip_suffix('*')), other.value) {
                    assert!(!narrow.starts_with(wide), "{}: `{}` has `{narrow}` after `{wide}*`", card.key, row.flag);
                }
            }
        }
    }
}

#[test]
fn a_card_that_names_no_flag_leaves_out_every_flag_of_the_line_and_the_tenth_card_is_one() {
    super::with_tenth(|| {
        let tenth = super::all().last().copied().expect("a tenth card");
        assert!(tenth.spec().restart_words.is_empty(), "the stand-in card has read nothing of any flag");
        let out = resume_words(tenth.spec(), Rule::Safe, &owned(&["--model", "x", "--anything"]));
        assert!(out.words.is_empty(), "{:?}", out.words);
        assert_eq!(out.left_out, owned(&["--model", "--anything"]));
    });
}

#[test]
fn a_flag_that_no_row_names_is_a_word_that_widens_and_is_left_out_with_its_value() {
    for vendor in [VendorId::Claude, VendorId::Codex, VendorId::Pi] {
        let out = under(vendor, Rule::Safe, &["--brand-new-switch", "--model", "x", "--brand-new-with-a-value", "v"]);
        assert_eq!(out.words, owned(&["--model", "x"]), "{vendor:?}");
        assert_eq!(out.left_out, owned(&["--brand-new-switch", "--brand-new-with-a-value"]), "{vendor:?}");
    }
}

#[test]
fn a_value_that_no_row_names_is_a_word_that_widens_where_the_flag_has_values_of_its_own() {
    let claude = |mode: &str| under(VendorId::Claude, Rule::Safe, &["--permission-mode", mode]);
    assert_eq!(claude("plan").words, owned(&["--permission-mode", "plan"]), "a mode that only asks");
    assert!(claude("bypassPermissions").words.is_empty());
    assert_eq!(claude("bypassPermissions").left_out, owned(&["--permission-mode"]));
    assert!(claude("a-mode-of-a-newer-version").words.is_empty(), "a mode that nothing here knows is not kept");
    let codex = |value: &str| under(VendorId::Codex, Rule::Safe, &["-c", value]);
    assert_eq!(codex("model_reasoning_effort=high").words, owned(&["-c", "model_reasoning_effort=high"]));
    assert!(codex("sandbox_mode=danger-full-access").words.is_empty());
    assert!(codex("sandbox_mode = \"danger-full-access\"").words.is_empty(), "spaces and quotes round the value say it as well");
    assert!(codex("some.other.key=1").words.is_empty(), "a key that nothing names can say anything");
}

#[test]
fn a_flag_given_with_its_value_joined_by_an_equals_sign_goes_the_same_way_as_with_a_space() {
    let kept = under(VendorId::Claude, Rule::Safe, &["--model=opus", "--permission-mode=plan", "--dangerously-skip-permissions"]);
    assert_eq!(kept.words, owned(&["--model=opus", "--permission-mode=plan"]));
    assert_eq!(kept.left_out, owned(&["--dangerously-skip-permissions"]));
    let widened = under(VendorId::Claude, Rule::Safe, &["--permission-mode=bypassPermissions"]);
    assert!(widened.words.is_empty());
    assert_eq!(widened.left_out, owned(&["--permission-mode"]), "the flag is named and its value is not");
}

#[test]
fn a_flag_that_takes_a_value_and_has_none_is_a_word_that_widens() {
    // `--model` last in a line, or followed by a flag: nothing says what it was given, and the next flag is never taken for its value.
    let out = under(VendorId::Claude, Rule::Safe, &["--model", "--dangerously-skip-permissions"]);
    assert!(out.words.is_empty(), "{:?}", out.words);
    assert_eq!(out.left_out, owned(&["--model", "--dangerously-skip-permissions"]));
    assert!(under(VendorId::Claude, Rule::Safe, &["--model"]).words.is_empty());
}

#[test]
fn the_words_after_two_dashes_and_the_messages_before_them_are_never_brought_back() {
    let out = under(VendorId::Claude, Rule::Safe, &["--model", "opus", "fix the build", "--", "--dangerously-skip-permissions", "more"]);
    assert_eq!(out.words, owned(&["--model", "opus"]));
    assert!(out.left_out.is_empty(), "words after the dashes are no flags of the agent's: {:?}", out.left_out);
    assert_eq!(under(VendorId::Claude, Rule::Same, &["--model", "opus", "fix the build", "--", "more"]).words, owned(&["--model", "opus", "fix the build", "--", "more"]));
}

#[test]
fn a_flag_that_takes_every_word_up_to_the_next_flag_goes_with_all_of_them() {
    let out = under(VendorId::Claude, Rule::Safe, &["--add-dir", "../a", "../b", "--model", "opus", "--allowedTools", "Bash", "Read", "--effort", "high"]);
    assert_eq!(out.words, owned(&["--add-dir", "../a", "../b", "--model", "opus", "--effort", "high"]));
    assert_eq!(out.left_out, owned(&["--allowedTools"]));
}

#[test]
fn a_session_and_a_first_message_are_left_out_without_a_word_of_it_being_said() {
    let out = under(VendorId::Claude, Rule::Safe, &["--resume", "abc-1", "--session-id", "def-2", "--model", "opus", "--fork-session"]);
    assert_eq!(out.words, owned(&["--model", "opus"]));
    assert!(out.left_out.is_empty(), "{:?}", out.left_out);
}

#[test]
fn a_flag_that_only_holds_the_agent_back_comes_back_under_plain_too() {
    // Without it the agent would come back with more than it had.
    let line = ["--permission-mode", "plan", "--model", "opus", "--dangerously-skip-permissions"];
    assert_eq!(under(VendorId::Claude, Rule::Plain, &line).words, owned(&["--permission-mode", "plan"]));
    assert_eq!(under(VendorId::Claude, Rule::Safe, &line).words, owned(&["--permission-mode", "plan", "--model", "opus"]));
    assert_eq!(under(VendorId::Claude, Rule::Same, &line).words, owned(&line));
    assert_eq!(under(VendorId::Codex, Rule::Plain, &["--sandbox", "read-only", "-m", "o3"]).words, owned(&["--sandbox", "read-only"]));
}

#[test]
fn a_flag_is_named_once_however_many_times_the_line_has_it_and_never_with_what_it_was_given() {
    let out = under(VendorId::Claude, Rule::Safe, &["--dangerously-skip-permissions", "--settings", "x", "--dangerously-skip-permissions", "--add-dir=secret-sk-123"]);
    assert_eq!(out.left_out, owned(&["--dangerously-skip-permissions"]));
    let by_value = under(VendorId::Claude, Rule::Safe, &["--permission-mode=bypassPermissions", "--made-up=sk-SECRET-1", "--weird flag with spaces", "-x"]);
    assert!(by_value.left_out.iter().all(|name| !name.contains('=') && !name.contains("SECRET") && !name.contains(' ')), "{:?}", by_value.left_out);
}

#[test]
fn a_line_is_cut_into_the_words_a_shell_reads_from_it() {
    let words = |line: &str| shell_words_on(line, false);
    assert_eq!(words("--model opus"), Some(owned(&["--model", "opus"])));
    assert_eq!(words("--append-system-prompt 'be brief' --model  opus"), Some(owned(&["--append-system-prompt", "be brief", "--model", "opus"])));
    assert_eq!(words("--append-system-prompt \"be \\\"very\\\" brief\""), Some(owned(&["--append-system-prompt", "be \"very\" brief"])));
    assert_eq!(words("--name=\"two words\" a\\ b"), Some(owned(&["--name=two words", "a b"])));
    assert_eq!(words("a'b c'd \"\" ''"), Some(owned(&["ab cd", "", ""])));
    assert_eq!(words("  "), Some(Vec::new()));
    assert_eq!(words("--model 'opus"), None, "a quote that is not closed is no line a shell would read");
    assert_eq!(words("--model \"opus"), None);
    assert_eq!(words("--model opus\\"), Some(owned(&["--model", "opus\\"])), "a backslash at the end of a line is only a backslash");
    assert_eq!(words("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude"), Some(owned(&["$CURSIO_BIN", "acp", "--name", "Claude Code", "--", "claude"])));
}

#[test]
fn on_windows_a_backslash_outside_quotes_is_a_character_of_a_path() {
    assert_eq!(shell_words_on("--settings C:\\Users\\me\\x.json --model opus", true), Some(owned(&["--settings", "C:\\Users\\me\\x.json", "--model", "opus"])));
    assert_eq!(shell_words_on("--settings \"C:\\Users\\me\\x.json\"", true), Some(owned(&["--settings", "C:\\Users\\me\\x.json"])));
}

#[test]
fn a_value_with_a_space_goes_back_as_one_word_quoted_for_the_shell() {
    let words = shell_words_on("--append-system-prompt 'be brief' --model opus", false).expect("a line");
    let kept = resume_words(VendorId::Claude.spec(), Rule::Same, &words);
    let line = crate::sessions::Product::Claude.resume_with_words("sess-1", kept.words).expect("claude goes back to a session");
    assert!(line.ends_with(" --append-system-prompt 'be brief' --model opus"), "{line}");
    let thread = crate::sessions::Product::Claude.chat_with_words(Some("sess-1"), &owned(&["--append-system-prompt", "be brief"])).expect("claude has a Thread");
    assert!(thread.ends_with(" --append-system-prompt 'be brief'"), "{thread}");
}

#[test]
fn the_rule_that_a_word_names_is_one_of_the_three_in_any_case_and_no_other() {
    for rule in Rule::ALL {
        assert_eq!(Rule::from_key(rule.key()), Some(rule));
        assert_eq!(Rule::from_key(&format!("  {}\n", rule.key().to_uppercase())), Some(rule));
    }
    assert_eq!(Rule::from_key(""), None);
    assert_eq!(Rule::from_key("sage"), None);
    assert_eq!(Rule::default(), Rule::Safe, "an agent that nothing was said for comes back as `safe`");
    assert_eq!(Rule::ALL.map(Rule::key), ["same", "safe", "plain"], "the words of the settings file never change");
}
