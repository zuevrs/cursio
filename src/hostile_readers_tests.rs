//! Readers of a stranger's bytes that had no hostile test of their own, found by the census of `pack_panic_surface_ratchet_1201` (the files with the most
//! places where a slice or an index could panic and no fuzz beside them): the block that Cursio keeps inside another program's YAML file, the words of a
//! limit message that say when it resets (and a clock that stands still or goes back), a saved scrollback and an agent's history file that a crash or
//! an older version left cut, and a file that may be a table. Each is given what a stranger might write (`mutate::run`) and may say nothing, never panic.

use crate::testkit::mutate::{self, INPUTS};

fn corpus(files: &[&str]) -> Vec<Vec<u8>> {
    files.iter().map(|file| file.as_bytes().to_vec()).collect()
}

// ---- the block in a YAML file (vendors/yaml_block) --------------------------------------------------------------------------

const YAML: &[&str] = &[
    "model: gpt\nhooks:\n  a: 1\nmcp_servers:\n  one:\n    command: x\n  two:\n    command: y\n",
    "# BEGIN cursio hooks\nhooks:\n  - run: x\n# END cursio hooks\nother: 1\n",
    "hooks:\n\t- tab\n  - space\n- top\n  \"quoted: key\": 1\nмодель: яя\n日本: 語\n",
    "mcp_servers: {a: {command: x}}\nhooks: [1, 2]\nkey: |\n  block\n  text\nlast: >\n",
    "# BEGIN cursio hooks\n# BEGIN cursio hooks\n# END cursio hooks\n# END cursio hooks\n# END cursio hooks\n",
    "hooks",
    "hooks:",
    ":\n:\n::\n- :\n-\n",
];

#[test]
fn the_yaml_file_of_another_program_is_edited_or_refused_and_never_panics() {
    use crate::vendors::yaml_block::{Block, names_under, put, quoted, seen, take};
    let hooks = Block::new("hooks", "hooks");
    let servers = Block::new("mcp_servers", "MCP servers");
    let body = vec!["  - run: cursio hook".to_string(), "    why: я".to_string()];
    let given = mutate::run("yaml block", &corpus(YAML), INPUTS, 0x7a31, |input| {
        let text = String::from_utf8_lossy(input);
        for block in [&hooks, &servers] {
            let _ = seen(Some(&text), block);
            let _ = take(Some(&text), block);
            if let Ok(Some(written)) = put(Some(&text), block, &body, "cursio uninstall") {
                // What was put is read back as the block that it is.
                let _ = seen(Some(&written), block);
                let _ = take(Some(&written), block);
            }
        }
        let _ = put(None, &hooks, &body, "x");
        let _ = names_under(&text, "mcp_servers");
        let _ = names_under(&text, "hooks");
        let _ = quoted(&text);
        for line in text.lines() {
            let _ = crate::vendors::yaml_block::is_key_line(line, "hooks");
        }
    });
    assert!(given >= INPUTS);
}

// ---- the words that say when a limit resets (accounts/reset_clock) ------------------------------------------------------

const RESETS: &[&str] = &[
    "You've hit your limit · resets 6:20pm (Asia/Calcutta)",
    "Your usage limit resets tomorrow 9am (Europe/Moscow)",
    "limit reached, resets Nov 14, 5am (Asia/Calcutta)",
    "resets at 11pm (America/New_York) and resets Feb 29, 1am (UTC)",
    "resets 6:20pm (",
    "resets (Asia/Calcutta)",
    "resets 99:99pm (Asia/Calcutta)\nresets Nov 31, 5am (UTC)",
    "resets 3pm (я/日本)",
    "resets 3pm (a/b/c/d/e/f/g/h/i/j/k/l/m/n/o/p/q/r/s/t/u/v/w/x/y/z)",
    "unresets 3pm (UTC) resets resets resets 3am (UTC)",
    "resets 1am (Europe/Moscow) resets 2am (Europe/Moscow) resets 3am (Europe/Moscow) resets 4am (Europe/Moscow) resets 5am (Europe/Moscow)",
];

#[test]
fn the_words_of_a_reset_are_a_moment_or_nothing_for_any_clock_that_a_computer_can_have() {
    for now in [-86_400 * 365, -1, 0, 1, 1_800_000_000, 4_000_000_000, 1 << 40] {
        let given = mutate::run("reset clock", &corpus(RESETS), INPUTS / 10, 0x4e5e ^ now as u64, |input| {
            let words = String::from_utf8_lossy(input);
            // The two ways that the callers make `lower` keep the length of `words`, which the reader counts on.
            let _ = crate::accounts::reset_clock::clock_reset(&words, &words.to_ascii_lowercase(), now);
        });
        assert!(given >= INPUTS / 10);
    }
}

// ---- a saved scrollback (scrollsave) -------------------------------------------------------------------------------------

#[test]
fn a_saved_scrollback_that_was_cut_or_written_by_another_version_is_read_or_refused_and_never_panics() {
    use crate::scrollsave::{Saved, decode, encode};
    let saved = Saved { cols: 80, rows: 24, saved_at: 1_800_000_000, lines: 3, text: b"one\r\ntwo\r\n\x1b[31mthree".to_vec() };
    let whole = encode(&saved, 1 << 20);
    assert_eq!(decode(&whole).as_ref(), Some(&saved), "what is written is read");
    let wide = Saved { cols: u16::MAX, rows: u16::MAX, saved_at: u64::MAX, lines: u32::MAX, text: "я日👨\u{200d}👩".as_bytes().to_vec() };
    let given = mutate::run("scrollback file", &[whole.clone(), encode(&wide, 1 << 20), encode(&saved, 4), Vec::new(), vec![0xff; 40]], INPUTS, 0x5c01, |input| {
        if let Some(read) = decode(input) {
            let _ = encode(&read, 1 << 20);
            let _ = encode(&read, 0);
        }
    });
    assert!(given >= INPUTS);
    for cut in 0..whole.len() {
        let _ = decode(&whole[..cut]);
    }
}

// ---- an agent's history file (acp/dsh_history) ---------------------------------------------------------------------------

const HISTORY: &[&str] = &[
    "{\"type\":\"user\",\"content\":\"hi\"}\n{\"type\":\"assistant\",\"content\":\"hello\"}\n",
    "{\"role\":\"user\",\"content\":[{\"type\":\"text\",\"text\":\"я日\"}]}\n{\"role\":\"assistant\",\"content\":null}\n{}\n[]\n\"x\"\n",
    "{\"type\":\"user\"\n{\"type\":\"assistant\",\"content\":\"cut",
    "\n\n\n   \n\t\n{\"content\":1e999}\n{\"content\":-0}\n",
];

#[test]
fn an_agents_history_file_is_a_history_or_nothing_and_never_a_panic() {
    use crate::acp::dsh_history::parse_jsonl;
    use crate::testkit::acp::dsh_history::decode_bytes;
    let given = mutate::run("dsh history", &corpus(HISTORY), INPUTS, 0xd51b, |input| {
        let _ = decode_bytes(input);
        let text = String::from_utf8_lossy(input);
        for most in [0, 1, 2, usize::MAX] {
            let _ = parse_jsonl(&text, most);
        }
    });
    assert!(given >= INPUTS);
}

// ---- a file that may be a table (table_file) -----------------------------------------------------------------------------

const TABLES: &[&str] = &[
    "a,b,c\n1,2,3\n4,5,6\n",
    "name\tage\nя\t7\n日本\t8\n",
    "a;b;c\n\"1;2\";\"x\"\"y\";3\n",
    "a|b\n1|2\n",
    "\"unclosed,cell\n1,2\n",
    "👨\u{200d}👩\u{200d}👧,é,\u{301}\n1,2\n",
    ",,,\n,,,\n",
];

#[test]
fn a_file_that_may_be_a_table_is_sniffed_and_fitted_and_never_panics() {
    use crate::table_file::{fit, is_number, looks_like_table, sniff, width_of};
    let given = mutate::run("table file", &corpus(TABLES), INPUTS, 0x7ab1, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = sniff(&text);
        let _ = looks_like_table(&text);
        let _ = is_number(&text);
        let _ = width_of(&text);
        for width in [0, 1, 2, 3, 7, 80, 1000] {
            let _ = fit(&text, width);
        }
        for line in text.lines() {
            let _ = fit(line, 3);
            let _ = is_number(line);
        }
    });
    assert!(given >= INPUTS);
}

// ---- a tree of JSON that an agent printed (json_fold) ---------------------------------------------------------------------

const JSON_TEXTS: &[&str] = &[
    "{\"a\":1,\"b\":[1,2,3],\"c\":{\"d\":null,\"e\":\"text\"},\"f\":true,\"g\":1.5e300}",
    "[{\"name\":\"я\",\"path\":\"/x/日本\"},{\"name\":\"b\"},[],{},[[[]]],\"👨\u{200d}👩\u{200d}👧\"]",
    "{\"deep\":{\"deep\":{\"deep\":{\"deep\":{\"deep\":{\"deep\":{\"deep\":{\"deep\":{\"deep\":{\"deep\":{\"deep\":1}}}}}}}}}}}",
    "{\"k\":\"a very long string that goes on and on and on and on and on and on and on and on and on and on and on and on and on\"}",
    "{\"\":1,\"é\":2,\"\\u0000\":3,\"a\\nb\":4}",
];

#[test]
fn a_json_that_an_agent_printed_is_folded_or_left_alone_and_never_panics() {
    use crate::json_fold::{lines, parse, preview, spread};
    let given = mutate::run("json fold", &corpus(JSON_TEXTS), INPUTS, 0x150f, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = spread(&text);
        if let Some(value) = parse(&text) {
            let _ = preview(&value);
            let _ = lines(&value, &|_| false);
            let _ = lines(&value, &|_| true);
            let _ = lines(&value, &|path| path.len() % 2 == 0);
        }
    });
    assert!(given >= INPUTS);
}

// ---- a listing that a program printed (cmdblocks/listing_lens) ---------------------------------------------------------

const LISTINGS: &[&str] = &[
    "total 8\ndrwxr-xr-x  2 me  staff   64 Dec  1 10:00 dir\n-rw-r--r--  1 me  staff  120 Dec  1 10:00 file.txt\n",
    "NAME      READY   STATUS    RESTARTS   AGE\napp-1     1/1     Running   0          2d\napp-2     0/1     Pending   0          1m\n",
    "a  b  c\n1  2  3\n4  5\n6\n",
    "имя   размер\nфайл  120\n日本  7\n",
    "┌───┬───┐\n│ a │ b │\n├───┼───┤\n│ 1 │ 2 │\n└───┴───┘\n",
    "                \n   \n\t\t\n",
];

#[test]
fn a_listing_that_a_program_printed_is_a_table_or_nothing_and_never_panics() {
    use crate::cmdblocks::listing_lens::{fitted, parse};
    let given = mutate::run("listing lens", &corpus(LISTINGS), INPUTS, 0x1157, |input| {
        let text = String::from_utf8_lossy(input);
        if let Some(table) = parse(&text) {
            let shown = table.text();
            for rows in [0, 1, 2, 5, 1000] {
                let _ = fitted(&shown, rows);
            }
        }
        for rows in [0, 1, 2, 5] {
            let _ = fitted(&text, rows);
        }
    });
    assert!(given >= INPUTS);
}

// ---- the colours of a screen's text (escapes) and the marks of a pane's report (marks) -----------------------------------

const COLOURED: &[&str] = &[
    "\x1b[31mred\x1b[0m plain \x1b[1;4;38;5;208morange\x1b[m \x1b[38;2;1;2;3mtrue\x1b[39m",
    "\x1b[48;5;17;38;2;255;255;255mbold\x1b[22;24;49m\nsecond \x1b[91;102mline\x1b[0m\r\n",
    "\x1b[38;5;\x1b[38;2;1;\x1b[;;;m\x1b[999999999999m\x1b[-1m\x1b[38:2::1:2:3m",
    "\x1b[31mя日\x1b[32m👨\u{200d}👩\x1b[0m\u{301}\x1b",
    "\x1b[\x1b]0;title\x07\x1b[31",
];

#[test]
fn the_colours_of_a_text_are_read_for_any_escape_a_program_can_print() {
    let given = mutate::run("colours", &corpus(COLOURED), INPUTS, 0xc010, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = crate::escapes::inked_lines(&text);
        let _ = crate::marks::decode(input);
    });
    assert!(given >= INPUTS);
}

// ---- the words of the window with holes in them (i18n) ---------------------------------------------------------------

#[test]
fn a_template_with_any_braces_is_filled_or_refused_and_never_panics() {
    let given = mutate::run("i18n template", &corpus(&["{} and {0} and {name}", "{{}} }} {{ {", "{x:>3} {:?} {0:}", "я{}日{name}é{", "}{", "{{{{}}}}{}{}{}"]), INPUTS, 0x1181, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = crate::i18n::render(&text, &[&1, &"two", &'я'], &[("name", &"value"), ("x", &3)]);
        let _ = crate::i18n::render(&text, &[], &[]);
        let _ = crate::i18n::unescape(&text);
        let _ = crate::i18n::rows(&text);
    });
    assert!(given >= INPUTS);
}