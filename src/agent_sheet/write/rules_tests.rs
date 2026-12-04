//! The rules of Cursor Agent's `permissions` lists, listed for its page and taken out one by a press (`rules`, `forget_rule`, `put_back_rule`), on throwaway files in a throwaway home. A press
//! takes THAT rule out of THAT list and nothing else: every other key, the order of the keys, the indent and the line ends stay, and the sign-in that the same file holds (a fake) is read
//! by nobody. The hostile cases are here: no file, no JSON, a key twice, a rule of a shape that nobody knows, a file nobody may write, a file that changed between the reading and the press,
//! a rule that stands in both lists, a rule with a quote and a line end in it. No real Cursor Agent runs, and no file of the person who runs the tests is read.

use super::json_tests::{CONFIG, CursorBench, EMAIL, TOKEN};
use super::tests::DAY;
use super::*;
use crate::agent_sheet::rules::{self, Listed};

fn listed(bench: &CursorBench) -> Listed {
    let facts = bench.home.facts(VendorId::Cursor);
    rules::read(VendorId::Cursor, facts.file.as_ref())
}

fn forget(bench: &CursorBench, list: RuleList, text: &str) -> Result<Gone, Refusal> {
    forget_rule_at(&bench.place(), list, text)
}

fn gone(list: RuleList, text: &str, at: usize, changed: bool) -> Gone {
    Gone { list, text: text.to_string(), at, changed }
}

/// What the page shows for a rule, in the order of the page: its list, its kind, the words of its line, and whether it has `Remove`.
fn lines(listed: &Listed) -> Vec<(RuleList, Option<&str>, &str, bool)> {
    listed.rules().iter().map(|rule| (rule.list, rule.kind.as_deref(), rule.shown.as_str(), rule.removable)).collect()
}

#[test]
fn the_rules_of_both_lists_are_listed_with_the_kind_the_rule_itself_says() {
    let bench = CursorBench::with("rules-list", CONFIG);
    let got = listed(&bench);
    assert_eq!(
        lines(&got),
        [(RuleList::Allow, Some("Shell"), "ls", true), (RuleList::Allow, Some("Read"), "src/**", true), (RuleList::Deny, Some("Shell"), "rm", true)]
    );
    let Listed::Rules { rules, more } = &got else { panic!("{got:?}") };
    assert_eq!((rules[0].text.as_str(), *more), ("Shell(ls)", 0));
    // Whatever the agent writes one day is a kind as the file says it; a rule with no brackets is its name, and one that cannot be taken apart (brackets that are not closed, no name before them) is the mark alone.
    let text = "{\"permissions\":{\"allow\":[\"Mcp(github:create_issue)\",\"WebFetch(domain:example.com)\",\"Shell(git commit -m \\\"a (b)\\\")\",\"Read\",\"Shell(ls\",\"(x)\",\"two words(x)\",\"Shell()\",\"9lives(x)\",\"Task(x-y_z)\"],\"deny\":[]}}";
    let got = rules::list_of(text);
    assert_eq!(
        lines(&got),
        [
            (RuleList::Allow, Some("Mcp"), "github:create_issue", true),
            (RuleList::Allow, Some("WebFetch"), "domain:example.com", true),
            // A command is told by its plain words, and the mark stands for the rest of it.
            (RuleList::Allow, Some("Shell"), "git commit -m \u{2026}", true),
            (RuleList::Allow, None, "Read", true),
            (RuleList::Allow, None, "Shell(\u{2026})", true),
            (RuleList::Allow, None, "\u{2026}", true),
            (RuleList::Allow, None, "\u{2026}", true),
            (RuleList::Allow, Some("Shell"), "", true),
            (RuleList::Allow, None, "9lives(x)", true),
            (RuleList::Allow, Some("Task"), "x-y_z", true),
        ]
    );
}

#[test]
fn a_rule_that_a_person_typed_and_one_that_the_agent_wrote_look_the_same() {
    // The agent writes the rule when it is told `always allow`: in the layout it has for the file, with a comma where a person puts none, in another order, with no line ends.
    let typed = "{\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(ls)\",\n      \"Read(src/**)\"\n    ],\n    \"deny\": []\n  }\n}\n";
    let written = "{\"permissions\":{\"deny\":[],\"allow\":[\"Shell(ls)\",\"Read(src/**)\"]}}";
    assert_eq!(rules::list_of(typed), rules::list_of(written));
    assert_eq!(rules::list_of(typed).rules().len(), 2);
}

#[test]
fn a_file_with_no_list_to_show_shows_none_and_a_file_that_is_not_what_it_takes_is_said_in_a_sentence() {
    // Nothing to list: no file, nothing in it, no `permissions`, lists with nothing in them.
    for (name, text) in [("empty", ""), ("blank", " \n"), ("object", "{}"), ("none", "{\"permissions\":{}}"), ("lists", "{\"permissions\":{\"allow\":[],\"deny\":[]}}"), ("other", "{\"permissions\":{\"ask\":[\"Shell(ls)\"]}}")] {
        let bench = CursorBench::with(&format!("rules-nothing-{name}"), text);
        assert_eq!(listed(&bench), Listed::Nothing, "{name}");
    }
    let bench = CursorBench::without_file("rules-no-file");
    assert_eq!(listed(&bench), Listed::Nothing);
    let bench = CursorBench::without_folder("rules-no-folder");
    assert_eq!(listed(&bench), Listed::Nothing);
    // A file that reads but that the editor does not take a rule out of says why, in words with nothing of the file in them, and lists none.
    for (name, text) in [
        ("comment", "{\n  // a note\n  \"permissions\": {\"allow\": [\"Shell(ls)\"]}\n}\n"),
        ("trailing", "{\"permissions\":{\"allow\":[\"Shell(ls)\"],}}"),
        ("twice", "{\"permissions\":{\"allow\":[\"Shell(ls)\"],\"allow\":[\"Read(x)\"]}}"),
        ("permissions-twice", "{\"permissions\":{\"allow\":[\"Shell(ls)\"]},\"permissions\":{}}"),
        ("string", "{\"permissions\":{\"allow\":\"Shell(ls)\"}}"),
        ("object", "{\"permissions\":{\"allow\":{\"Shell(ls)\":true}}}"),
        ("array", "{\"permissions\":[\"Shell(ls)\"]}"),
        ("root", "[\"Shell(ls)\"]"),
    ] {
        let bench = CursorBench::with(&format!("rules-not-listed-{name}"), text);
        let got = listed(&bench);
        let Listed::Unlisted(words) = got else { panic!("{name}: {got:?}") };
        assert!(!words.contains("Shell") && !words.contains("note"), "{name}: {words}");
        assert!(words.ends_with("in the file."), "{name}: {words}");
    }
}

#[test]
fn a_file_that_cannot_be_read_has_no_list_and_reading_never_writes() {
    let bench = CursorBench::without_file("rules-folder");
    std::fs::create_dir_all(&bench.file).unwrap();
    assert_eq!(listed(&bench), Listed::Nothing);
    let bench = CursorBench::with("rules-bytes", "");
    std::fs::write(&bench.file, [0xc3, 0x28, b'{']).unwrap();
    assert_eq!(listed(&bench), Listed::Nothing);
    let bench = CursorBench::with("rules-never-writes", CONFIG);
    let before = bench.home.snapshot();
    assert_eq!(listed(&bench).rules().len(), 3);
    assert_eq!(bench.home.snapshot(), before, "not a byte, a folder or a time of the home changed");
}

#[test]
fn a_rule_of_a_shape_nobody_knows_is_shown_as_the_mark_alone_and_has_no_remove() {
    let text = "{\n  \"permissions\": {\n    \"allow\": [7, {\"k\": [1, 2]}, [\"x\"], null, true, \"Shell(ls)\"],\n    \"deny\": []\n  }\n}\n";
    let bench = CursorBench::with("rules-shapes", text);
    let got = listed(&bench);
    assert_eq!(
        lines(&got),
        [
            (RuleList::Allow, None, "\u{2026}", false),
            (RuleList::Allow, None, "\u{2026}", false),
            (RuleList::Allow, None, "\u{2026}", false),
            (RuleList::Allow, None, "\u{2026}", false),
            (RuleList::Allow, None, "\u{2026}", false),
            (RuleList::Allow, Some("Shell"), "ls", true),
        ]
    );
    // Pressed all the same (a script could), what is no string is no rule that is taken out by its text, and it is kept as the file has it.
    for value in ["7", "{\"k\":[1,2]}", "[\"x\"]", "null", "true"] {
        assert_eq!(forget(&bench, RuleList::Allow, value), Ok(gone(RuleList::Allow, value, 0, false)), "{value}");
    }
    bench.untouched(text);
    // The rule that is one is taken out and the rest stays as it was.
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Ok(gone(RuleList::Allow, "Shell(ls)", 5, true)));
    assert_eq!(bench.text(), "{\n  \"permissions\": {\n    \"allow\": [7, {\"k\": [1, 2]}, [\"x\"], null, true],\n    \"deny\": []\n  }\n}\n");
}

#[test]
fn a_rule_with_a_quote_a_line_end_or_a_tab_in_it_is_shown_on_one_line_and_taken_out_by_what_it_says() {
    let rule = "Shell(echo \"hi\"\nthere\tnow)";
    let text = format!("{{\n  \"permissions\": {{\n    \"allow\": [\n      {},\n      \"Read(a)\"\n    ]\n  }}\n}}\n", json::json_string(rule));
    assert!(text.contains("\\\"hi\\\"\\nthere\\tnow"), "{text}");
    let bench = CursorBench::with("rules-escapes", &text);
    let got = listed(&bench);
    // The words that are safe to show end at the first one that is not plain (the quote), so neither the line end nor the tab is drawn; the rule that a press takes out is the whole text.
    assert_eq!(lines(&got)[0], (RuleList::Allow, Some("Shell"), "echo \u{2026}", true));
    assert_eq!(got.rules()[0].text, rule);
    assert_eq!(forget(&bench, RuleList::Allow, rule), Ok(gone(RuleList::Allow, rule, 0, true)));
    assert_eq!(bench.text(), "{\n  \"permissions\": {\n    \"allow\": [\n      \"Read(a)\"\n    ]\n  }\n}\n");
    // Put back, it is the same rule with the same escapes.
    assert_eq!(put_back_rule_at(&bench.place(), &gone(RuleList::Allow, rule, 0, true)), Ok(true));
    assert_eq!(bench.text(), text);
}

#[test]
fn a_long_rule_is_cut_and_a_list_of_more_than_forty_says_how_many_it_leaves_out() {
    let long = format!("Read({})", "x".repeat(300));
    let many: Vec<String> = (0..45).map(|at| format!("\"Read(f{at})\"")).collect();
    let text = format!("{{\"permissions\":{{\"allow\":[{},{}],\"deny\":[\"Shell(rm)\"]}}}}", json::json_string(&long), many.join(","));
    let got = rules::list_of(&text);
    let Listed::Rules { rules, more } = &got else { panic!("{got:?}") };
    assert_eq!((rules.len(), *more), (rules::MOST_RULES, 47 - rules::MOST_RULES));
    assert_eq!(rules[0].kind.as_deref(), Some("Read"));
    assert!(rules[0].shown.chars().count() <= 81 && rules[0].shown.ends_with('\u{2026}'), "{}", rules[0].shown);
    assert_eq!(rules[0].text, long, "the rule is whole where it is pressed");
    // The ones that are left out are the last of the list, the denied ones with them.
    assert_eq!(rules.last().unwrap().shown, "f38");
}

#[test]
fn a_press_takes_that_rule_out_of_that_list_alone_and_every_other_byte_of_the_file_stays() {
    let both = "{\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(ls)\",\n      \"Read(src/**)\",\n      \"Shell(ls)\"\n    ],\n    \"deny\": [\n      \"Shell(ls)\",\n      \"Shell(rm)\"\n    ]\n  },\n  \"other\": true\n}\n";
    let bench = CursorBench::with("rules-both", both);
    // The rule is in both lists, and twice in one: the first of this list is the one that goes.
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Ok(gone(RuleList::Allow, "Shell(ls)", 0, true)));
    let one = both.replacen("      \"Shell(ls)\",\n", "", 1);
    assert_eq!(bench.text(), one);
    assert_eq!(forget(&bench, RuleList::Deny, "Shell(ls)"), Ok(gone(RuleList::Deny, "Shell(ls)", 0, true)));
    let two = one.replacen("      \"Shell(ls)\",\n", "", 1);
    assert_eq!(bench.text(), two);
    assert_eq!(two, "{\n  \"permissions\": {\n    \"allow\": [\n      \"Read(src/**)\",\n      \"Shell(ls)\"\n    ],\n    \"deny\": [\n      \"Shell(rm)\"\n    ]\n  },\n  \"other\": true\n}\n");
    // The last of a list goes with the comma that was before it, and the list that is left with nothing is a list with nothing.
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Ok(gone(RuleList::Allow, "Shell(ls)", 1, true)));
    assert_eq!(forget(&bench, RuleList::Deny, "Shell(rm)"), Ok(gone(RuleList::Deny, "Shell(rm)", 0, true)));
    assert_eq!(bench.text(), "{\n  \"permissions\": {\n    \"allow\": [\n      \"Read(src/**)\"\n    ],\n    \"deny\": []\n  },\n  \"other\": true\n}\n");
    // A rule that is in no list, or only in the other, is nothing to take out: no write, no backup beyond the one of the first change.
    let before = bench.text();
    assert_eq!(forget(&bench, RuleList::Deny, "Read(src/**)"), Ok(gone(RuleList::Deny, "Read(src/**)", 0, false)));
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(rm)"), Ok(gone(RuleList::Allow, "Shell(rm)", 0, false)));
    assert_eq!(forget(&bench, RuleList::Allow, ""), Ok(gone(RuleList::Allow, "", 0, false)));
    assert_eq!(bench.text(), before);
    // The text is compared as it is: a rule is not found by a part of it, by another case, or with a space more.
    for other in ["read(src/**)", "Read(src/**) ", " Read(src/**)", "Read(src", "Read(src/**)\n"] {
        assert_eq!(forget(&bench, RuleList::Allow, other), Ok(gone(RuleList::Allow, other, 0, false)), "{other:?}");
    }
    assert_eq!(bench.text(), before);
}

#[test]
fn every_other_key_the_sign_in_and_the_layout_of_the_file_stay_when_a_rule_goes() {
    let bench = CursorBench::with("rules-keeps", CONFIG);
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Ok(gone(RuleList::Allow, "Shell(ls)", 0, true)));
    assert_eq!(bench.text(), CONFIG.replacen("      \"Shell(ls)\",\n", "", 1));
    assert!(bench.text().contains(TOKEN) && bench.text().contains(EMAIL) && bench.text().contains("\"unknownKey\": [1, {\"deep\": null}]"));
    // Another layout, and another way to end a line: all that the person has is what comes back.
    let tabs = CONFIG.replace("  ", "\t");
    let crlf = CONFIG.replace('\n', "\r\n");
    let marked = format!("\u{feff}{CONFIG}");
    let four = CONFIG.replace("  ", "    ");
    for (name, text, line) in [
        ("tabs", tabs, "\t\t\t\"Shell(ls)\",\n"),
        ("crlf", crlf, "      \"Shell(ls)\",\r\n"),
        ("bom", marked, "      \"Shell(ls)\",\n"),
        ("four", four, "            \"Shell(ls)\",\n"),
    ] {
        let bench = CursorBench::with(&format!("rules-layout-{name}"), &text);
        assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Ok(gone(RuleList::Allow, "Shell(ls)", 0, true)), "{name}");
        assert_eq!(bench.text(), text.replacen(line, "", 1), "{name}");
    }
    // Two kinds of line end are left alone.
    let mixed = CONFIG.replacen('\n', "\r\n", 1);
    let bench = CursorBench::with("rules-mixed", &mixed);
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Err(Refusal::MixedBreaks));
    bench.untouched(&mixed);
}

#[test]
fn no_file_means_no_write_and_no_folder_is_made() {
    let bench = CursorBench::without_file("rules-press-no-file");
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Ok(gone(RuleList::Allow, "Shell(ls)", 0, false)));
    assert!(!bench.file.exists());
    assert_eq!(put_back_rule_at(&bench.place(), &gone(RuleList::Allow, "Shell(ls)", 0, true)), Ok(false));
    assert!(!bench.file.exists(), "an Undo does not make a file that is gone");
    let bench = CursorBench::without_folder("rules-press-no-folder");
    assert_eq!(forget(&bench, RuleList::Deny, "Shell(rm)"), Ok(gone(RuleList::Deny, "Shell(rm)", 0, false)));
    assert!(!bench.home.path(".cursor").exists() && !bench.copies.exists());
}

#[test]
fn a_file_that_is_no_json_or_has_a_key_twice_or_cannot_be_written_is_left_as_it_is_in_plain_words() {
    let cases: [(&str, Refusal); 5] = [
        ("{\n  // a note\n  \"permissions\": {\"allow\": [\"Shell(ls)\"]}\n}\n", Refusal::NotValidJson { line: Some(2) }),
        ("{\"permissions\":{\"allow\":[\"Shell(ls)\"],}}", Refusal::NotValidJson { line: Some(1) }),
        ("{\"permissions\":{\"allow\":[\"Shell(ls)\"],\"allow\":[]}}", Refusal::Twice),
        ("{\"permissions\":{\"allow\":\"Shell(ls)\"}}", Refusal::NotOneValue),
        ("{\"permissions\":[\"Shell(ls)\"]}", Refusal::NotOneValue),
    ];
    for (at, (text, refusal)) in cases.into_iter().enumerate() {
        let bench = CursorBench::with(&format!("rules-refuse-{at}"), text);
        assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Err(refusal.clone()), "{text:?}");
        assert_eq!(put_back_rule_at(&bench.place(), &gone(RuleList::Allow, "Shell(ls)", 0, true)), Err(refusal.clone()), "{text:?}");
        bench.untouched(text);
        let words = refusal.words("Cursor Agent");
        assert!(!words.contains("Shell") && !words.contains("note"), "{words}");
    }
    // A file that is not text, a folder in its place, and a file that nobody may write: the words of the system, and the file as it was.
    let bench = CursorBench::with("rules-refuse-bytes", "");
    std::fs::write(&bench.file, [0xc3, 0x28, b'{']).unwrap();
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Err(Refusal::NotText));
    let bench = CursorBench::without_file("rules-refuse-folder");
    std::fs::create_dir_all(&bench.file).unwrap();
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Err(Refusal::NotAFile));
    let bench = CursorBench::with("rules-refuse-readonly", CONFIG);
    let mut mark = std::fs::metadata(&bench.file).unwrap().permissions();
    mark.set_readonly(true);
    std::fs::set_permissions(&bench.file, mark.clone()).unwrap();
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Err(Refusal::Failed("permission was denied".to_string())));
    #[allow(clippy::permissions_set_readonly_false)]
    {
        mark.set_readonly(false);
    }
    std::fs::set_permissions(&bench.file, mark).unwrap();
    bench.untouched(CONFIG);
}

#[test]
fn a_press_finds_the_rule_by_its_text_when_the_file_changed_after_the_page_read_it() {
    let bench = CursorBench::with("rules-moved", CONFIG);
    // The page read `Shell(ls)` first of the allowed ones. The agent wrote the file again in the meantime: another order, one more rule, another indent.
    let page = listed(&bench);
    assert_eq!(page.rules()[0].text, "Shell(ls)");
    let theirs = "{\n    \"permissions\": {\n        \"allow\": [\n            \"Write(docs/**)\",\n            \"Read(src/**)\",\n            \"Shell(ls)\"\n        ]\n    }\n}\n";
    std::fs::write(&bench.file, theirs).unwrap();
    assert_eq!(forget(&bench, RuleList::Allow, "Shell(ls)"), Ok(gone(RuleList::Allow, "Shell(ls)", 2, true)));
    assert_eq!(bench.text(), "{\n    \"permissions\": {\n        \"allow\": [\n            \"Write(docs/**)\",\n            \"Read(src/**)\"\n        ]\n    }\n}\n");
    // And the rule that the page saw is gone from the file by now: the press is nothing, and the file is the agent's.
    let before = bench.text();
    assert_eq!(forget(&bench, RuleList::Deny, "Shell(rm)"), Ok(gone(RuleList::Deny, "Shell(rm)", 0, false)));
    assert_eq!(bench.text(), before);
    // A write between the reading of the press and its saving is not written over.
    let file = bench.file.clone();
    let done = edit_json(&bench.place(), false, |base| {
        std::fs::write(&file, "{\"theirs\":true}\n").unwrap();
        json::remove_element(base, &["permissions", "allow"], "Read(src/**)")
    });
    assert_eq!(done, Err(Refusal::Changed));
    assert_eq!(bench.text(), "{\"theirs\":true}\n");
}

#[test]
fn undo_puts_the_rule_back_where_it_stood_and_the_file_back_byte_for_byte_and_a_second_undo_is_nothing() {
    for (list, rule, at) in [(RuleList::Allow, "Shell(ls)", 0), (RuleList::Allow, "Read(src/**)", 1), (RuleList::Deny, "Shell(rm)", 0)] {
        let bench = CursorBench::with(&format!("rules-undo-{}-{at}", list.key()), CONFIG);
        let taken = forget(&bench, list, rule).unwrap();
        assert_eq!(taken, gone(list, rule, at, true));
        assert_ne!(bench.text(), CONFIG);
        assert_eq!(put_back_rule_at(&bench.place(), &taken), Ok(true), "{rule}");
        assert_eq!(bench.text(), CONFIG, "{rule}");
        assert_eq!(put_back_rule_at(&bench.place(), &taken), Ok(false), "{rule}: a rule that is in the list is not put in twice");
        assert_eq!(bench.text(), CONFIG);
        assert_eq!(bench.copy_names(), ["cli-config-2026-11-10.json"], "one backup for the day, and it is how the file stood");
        assert_eq!(std::fs::read_to_string(bench.copies.join("cli-config-2026-11-10.json")).unwrap(), CONFIG);
    }
    // What was added to the list since stays, and what was put back goes where it stood.
    let bench = CursorBench::with("rules-undo-added", CONFIG);
    let taken = forget(&bench, RuleList::Allow, "Shell(ls)").unwrap();
    std::fs::write(&bench.file, bench.text().replace("\"Read(src/**)\"", "\"Read(src/**)\",\n      \"Write(new)\"")).unwrap();
    assert_eq!(put_back_rule_at(&bench.place(), &taken), Ok(true));
    assert_eq!(bench.text(), CONFIG.replacen("\"Read(src/**)\"", "\"Read(src/**)\",\n      \"Write(new)\"", 1));
    // The list that was taken out of the file since is made again with the rule alone in it, and the file is still JSON.
    let bench = CursorBench::with("rules-undo-list-gone", "{\n  \"permissions\": {\n    \"deny\": []\n  }\n}\n");
    assert_eq!(put_back_rule_at(&bench.place(), &gone(RuleList::Allow, "Shell(ls)", 3, true)), Ok(true));
    assert_eq!(bench.text(), "{\n  \"permissions\": {\n    \"deny\": [],\n    \"allow\": [\"Shell(ls)\"]\n  }\n}\n");
    assert_eq!(rules::list_of(&bench.text()).rules().len(), 1);
}

#[test]
fn rules_taken_out_one_after_the_other_come_back_by_as_many_puts_the_last_first_and_the_file_is_as_it_was() {
    // The page keeps what each press of `Remove` took out and a press of `Undo` puts back the last of them, so a second `Remove` does not take away the way back of the first.
    let bench = CursorBench::with("rules-undo-stack", CONFIG);
    let mut taken = Vec::new();
    for (list, rule) in [(RuleList::Allow, "Shell(ls)"), (RuleList::Deny, "Shell(rm)"), (RuleList::Allow, "Read(src/**)")] {
        taken.push(forget(&bench, list, rule).unwrap());
    }
    // `Read(src/**)` stood second when the page was read and stands first once `Shell(ls)` is gone: a put goes where the rule stood when its own press took it.
    assert_eq!(taken.iter().map(|gone| (gone.text.as_str(), gone.at, gone.changed)).collect::<Vec<_>>(), [("Shell(ls)", 0, true), ("Shell(rm)", 0, true), ("Read(src/**)", 0, true)]);
    assert_eq!(listed(&bench), Listed::Nothing, "every rule is out, and the lists that stay say nothing");
    let mut back = Vec::new();
    while let Some(gone) = taken.pop() {
        assert_eq!(put_back_rule_at(&bench.place(), &gone), Ok(true), "{gone:?}");
        back.push(lines(&listed(&bench)).len());
    }
    assert_eq!(back, [1, 2, 3], "one more rule at each press of Undo");
    assert_eq!(rules::list_of(&bench.text()), rules::list_of(CONFIG), "the three rules are listed as they were, in the order they were in");
    assert_eq!(bench.text(), CONFIG, "and the file is the file that it was");
    // A rule that stands in its list is not put in a second time, so a press of Undo that comes twice writes nothing the second time.
    assert_eq!(put_back_rule_at(&bench.place(), &gone(RuleList::Allow, "Shell(ls)", 0, true)), Ok(false));
    assert_eq!(bench.text(), CONFIG);
}

#[test]
fn the_backup_of_the_day_is_the_file_as_it_stood_before_the_first_press_of_it() {
    let bench = CursorBench::with("rules-backup", CONFIG);
    forget(&bench, RuleList::Allow, "Shell(ls)").unwrap();
    forget(&bench, RuleList::Deny, "Shell(rm)").unwrap();
    assert_eq!(bench.copy_names(), ["cli-config-2026-11-10.json"]);
    assert_eq!(std::fs::read_to_string(bench.copies.join("cli-config-2026-11-10.json")).unwrap(), CONFIG);
    assert_eq!(bench.in_the_folder(), ["cli-config.json"], "never beside the person's file");
}

#[test]
fn only_the_agent_whose_card_has_the_rules_and_a_file_that_is_plain_json_has_them_taken_out() {
    assert_eq!(rules::TAKES_OUT, [VendorId::Cursor]);
    for vendor in VendorId::ALL {
        assert_eq!(rules::takes_out(vendor), vendor == VendorId::Cursor, "{vendor:?}");
    }
    // Claude Code has the same key in the same shape and its file is not Cursio's to edit here: the press is refused before the file is read.
    let home = crate::agent_sheet::test_home::TestHome::new("rules-claude");
    let text = "{\"permissions\":{\"allow\":[\"Bash(ls:*)\"]}}\n";
    let file = home.write(".claude/settings.json", text);
    let place = Place { vendor: VendorId::Claude, file: &file, copies: home.path("cursio/settings-backups/claude"), day: DAY.to_string() };
    assert_eq!(forget_rule_at(&place, RuleList::Allow, "Bash(ls:*)"), Err(Refusal::NotAKey));
    assert_eq!(put_back_rule_at(&place, &gone(RuleList::Allow, "Bash(ls:*)", 0, true)), Err(Refusal::NotAKey));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let facts = home.facts(VendorId::Claude);
    assert_eq!(rules::read(VendorId::Claude, facts.file.as_ref()), Listed::Nothing);
}

#[test]
fn nothing_of_the_sign_in_is_listed_said_or_kept_in_what_a_press_returns() {
    let bench = CursorBench::with("rules-sign-in", CONFIG);
    let got = listed(&bench);
    let taken = forget(&bench, RuleList::Allow, "Shell(ls)").unwrap();
    let said = format!("{got:?} {taken:?} {:?} {:?}", rules::list_of(CONFIG), bench.home.facts(VendorId::Cursor));
    assert!(!said.contains(TOKEN) && !said.contains(EMAIL), "{said}");
    // The keys beside the two lists are never read: a rule that is shown is a word of a list.
    assert!(got.rules().iter().all(|rule| !rule.text.contains("authInfo") && !rule.shown.contains("authInfo")));
}

#[test]
fn a_secret_in_a_command_rule_is_in_the_text_that_a_press_takes_out_and_never_in_the_words_that_are_shown() {
    // Main's third rule of the sheet holds for the list that has `Remove` too: the page tells a command by its plain words, and the whole rule stays in the file and in what a press names.
    let rule = "Shell(curl -H FAKE-SECRET-VALUE-0004:*)";
    let text = format!("{{\"permissions\":{{\"allow\":[{}],\"deny\":[]}}}}", json::json_string(rule));
    let got = rules::list_of(&text);
    let listed = got.rules();
    assert_eq!((listed[0].kind.as_deref(), listed[0].shown.as_str(), listed[0].reduced, listed[0].removable), (Some("Shell"), "curl \u{2026}", true, true));
    assert!(!listed[0].shown.contains("FAKE-SECRET") && listed[0].text == rule, "the whole rule is what a press takes out and is never what is drawn");
}
