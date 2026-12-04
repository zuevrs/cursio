//! A start of Claude Code that names NO mode (build224, A2). Since the adapter 0.101.0 and Claude Code 2.1.283 a session that nothing asked to begin in
//! a mode begins in `auto`, which changes files without asking, so a plain `claude` is no longer a start at the floor: it asks for what `auto` lets
//! it do (`PowerTable::bare`), and a word that names a mode (`--permission-mode`, `--dangerously-skip-permissions`, `--settings` with the key of the
//! mode, and `cursio acp --mode` or `--side mode=...` for a Thread) takes its place. The other cards read as they did, but Antigravity's, which says the same of its
//! `auto` (the settings table of its CLI commands page, read on 2026-11-18). Pure: no pane, no process (the server's door is `server_power_bare_tests.rs`).

use super::power::*;
use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

const ADAPTER: &str = "npx -y @agentclientprotocol/claude-agent-acp@0.113.0";

fn thread(mode: Option<&str>) -> String {
    let mode = mode.map(|mode| format!(" --mode {mode}")).unwrap_or_default();
    format!("\"$CURSIO_BIN\" acp --name 'Claude Code'{mode} -- {ADAPTER}")
}

#[test]
fn a_plain_start_of_claude_code_asks_for_what_the_mode_it_begins_in_lets_it_do() {
    for line in [
        "claude",
        "claude --model opus",
        "claude 'fix the tests'",
        "cd src && claude",
        "npx -y @anthropic-ai/claude-code@latest",
        // Words that name no mode leave the start where it was: a tool that is allowed, a folder that is added, a flag that only offers the
        // dangerous mode in a menu and does not begin in it, and settings that hold no mode.
        "claude --allowedTools Bash",
        "claude --add-dir /work/other",
        "claude --allow-dangerously-skip-permissions",
        "claude --settings '{\"hooks\":{}}'",
        &thread(None),
    ] {
        assert_eq!(asked_by(line), Level::Edits, "{line}: it begins in auto");
        assert_eq!(level_by(line), Level::Edits, "{line}: and may change files without asking");
    }
}

#[test]
fn a_word_that_names_a_mode_takes_the_place_of_the_mode_it_begins_in() {
    let table = [
        ("claude --permission-mode default", Level::Safe),
        ("claude --permission-mode plan", Level::Safe),
        ("claude --permission-mode manual", Level::Safe),
        ("claude --permission-mode dontAsk", Level::Safe),
        ("claude --permission-mode=plan", Level::Safe),
        ("claude --permission-mode acceptEdits", Level::Edits),
        ("claude --permission-mode auto", Level::Edits),
        ("claude --permission-mode bypassPermissions", Level::Full),
        ("claude --dangerously-skip-permissions", Level::Full),
        ("claude --model opus --permission-mode plan", Level::Safe),
        ("claude --permission-mode plan --allowedTools Bash", Level::Safe),
        ("claude --settings '{\"permissions\":{\"defaultMode\":\"default\"}}'", Level::Safe),
        ("claude --settings '{\"permissions\":{\"defaultMode\":\"plan\"}}'", Level::Safe),
        ("claude --settings '{\"permissions\":{\"defaultMode\":\"dontAsk\"}}'", Level::Safe),
        ("claude --settings '{\"permissions\":{\"defaultMode\":\"acceptEdits\"}}'", Level::Edits),
        ("claude --settings '{\"permissions\":{\"defaultMode\":\"auto\"}}'", Level::Edits),
        ("claude --settings '{\"permissions\":{\"defaultMode\":\"bypassPermissions\"}}'", Level::Full),
    ];
    for (line, level) in table {
        assert_eq!(asked_by(line), level, "{line}");
        assert_eq!(level_by(line), level, "{line}: what it is at least follows what it asks, the floor being Safe");
    }
}

#[test]
fn a_thread_names_its_mode_by_cursio_acp_and_a_side_by_its_setting() {
    let table = [
        (thread(Some("default")), Level::Safe),
        (thread(Some("plan")), Level::Safe),
        (thread(Some("dontAsk")), Level::Safe),
        (thread(Some("acceptEdits")), Level::Edits),
        (thread(Some("auto")), Level::Edits),
        (thread(Some("bypassPermissions")), Level::Full),
        // A mode that the card does not name is not guessed at, and it names no mode: `cursio acp` asks the agent for the id word for word, the agent
        // does not offer it, and the session begins where it begins when it is told none (`bare`), so a near spelling is no way to a start at the floor.
        (thread(Some("somethingNew")), Level::Edits),
        (thread(Some("PLAN")), Level::Edits),
        // The line of a side of the Thread (`chat_ui/side/line.rs`): it is held to reading by the setting `mode=plan` of `cursio acp`, which is a mode that
        // the start names, so it is a read-only start and not one in auto (a side that asked for Edits would be refused whole, and no side would open).
        (format!("\"$CURSIO_BIN\" acp --name 'Claude Code' --approve ask --tools none --fork abc123 --side mode=plan -- {ADAPTER}"), Level::Safe),
    ];
    for (line, level) in table {
        assert_eq!(asked_by(&line), level, "{line}");
    }
    // The first mode that is named is the Thread's, and the words of a later agent are its own: `--mode` after the `--` is not Cursio's.
    assert_eq!(asked_by(&format!("\"$CURSIO_BIN\" acp --name 'Claude Code' -- {ADAPTER} --mode plan")), Level::Edits);
}

#[test]
fn the_other_eight_cards_read_as_they_did_and_only_claude_says_what_a_plain_start_begins_in() {
    // (key, what a plain start of it asks for, what it is at least): a plain start of the others asks for nothing, and pi has no approval step. Mended to the NEW fact (the
    // Antigravity pack, item 5): a plain start of Antigravity asks for what its `auto` lets it do, as Claude Code's does.
    let table = [
        ("claude", Level::Edits, Level::Edits),
        ("codex", Level::Safe, Level::Safe),
        ("omp", Level::Safe, Level::Safe),
        ("pi", Level::Safe, Level::Full),
        ("cursor", Level::Safe, Level::Safe),
        ("opencode", Level::Safe, Level::Safe),
        ("gemini", Level::Safe, Level::Safe),
        // Mended to the NEW fact (pack_grok_real_look_card_m): Grok has a table (its real help and its page of permissions); a plain start of it asks for nothing and it is Safe at least, with no `bare` row: its Thread lists no mode.
        ("grok", Level::Safe, Level::Safe),
        ("dsh", Level::Unknown, Level::Unknown),
        // Mended to the new fact (the card of Droid): a row for it, the nine others being what they were. Its words are those of `droid exec`; a plain start of `droid` asks for none
        // of them, and its floor is the read-only one.
        ("droid", Level::Safe, Level::Safe),
        // Mended to the new fact: Hermes Agent is the eleventh card and had no table of power (what a word of its start line allows was not known: its permission
        // choice is an option of the session), so, like dsh, a plain start of it was read as Unknown. Mended again (the real look of 2026-11-21, item 5): its `--help` says what `--yolo` does,
        // so its card is known, and a plain start of it asks for nothing and is at the floor, as Droid's is.
        ("hermes", Level::Safe, Level::Safe),
        // Antigravity, the twelfth card: `agentMode` is `auto` where it is available (v1.5.7+), so a start that names no mode may change files without asking.
        ("antigravity", Level::Edits, Level::Edits),
        ("devin", Level::Safe, Level::Safe),
    ];
    assert_eq!(table.len(), VendorId::ALL.len(), "a card that is not in this table is read by nobody");
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let (_, asked, level) = *table.iter().find(|(key, ..)| *key == card.key).unwrap_or_else(|| panic!("{}: not in the table", card.key));
        assert_eq!(
            card.power.bare.is_some(),
            card.key == "claude" || card.key == "antigravity",
            "{}: only the plain start of Claude Code and of Antigravity is not a start at the floor",
            card.key
        );
        let program = card.binaries[0];
        assert_eq!(asked_by(program), asked, "{}: what a plain start asks for", card.key);
        assert_eq!(level_by(program), level, "{}: what a plain start may do", card.key);
        assert_eq!(power_of(&[], card), level, "{}: and `power_of` agrees", card.key);
    }
}

#[test]
fn what_a_start_begins_in_is_a_mode_the_card_has_a_row_for_and_the_flags_that_name_one_are_its_own() {
    let card = VendorId::Claude.spec();
    let bare = card.power.bare.expect("Claude Code's card says what a plain start begins in");
    let row = mode_row(card, bare.mode).expect("the mode that a plain start begins in is a row of the card");
    assert_eq!(row.level, bare.level, "the level of a plain start is the level of that mode's row");
    assert!(bare.level.above(card.power.floor), "a plain start that is not above the floor would need no word of its own");
    assert!(!bare.way_out.is_empty() && !bare.why.is_empty());
    assert!(
        bare.mode_flags.iter().all(|flag| card.power.words.iter().any(|word| word.flags.contains(flag))),
        "every flag that names a mode is one that the card reads"
    );
    // The words of the way out are what the refusal tells the helper to do, so each of them is a start that is not above Safe.
    for line in ["claude --permission-mode plan", "claude --permission-mode manual"] {
        assert_eq!(asked_by(line), Level::Safe, "{line}");
    }
}

#[test]
fn a_manager_that_was_started_with_no_mode_is_read_at_the_mode_it_begins_in_until_its_thread_says_another() {
    let manager = words("claude");
    assert_eq!(level_of(&manager), Some(Level::Edits));
    assert_eq!(reading_of(&manager, None).map(|reading| reading.level), Some(Level::Edits));
    // A Thread says its mode (`Settings`), and what its card says that mode lets it do is what it may do now.
    for (mode, level) in [("plan", Level::Safe), ("default", Level::Safe), ("auto", Level::Edits), ("acceptEdits", Level::Edits), ("bypassPermissions", Level::Full)] {
        assert_eq!(reading_of(&manager, Some(mode)).map(|reading| reading.level), Some(level), "{mode}");
    }
    // One that was started in a mode is what that mode says.
    assert_eq!(level_of(&words("claude --permission-mode plan")), Some(Level::Safe));
    assert_eq!(level_of(&words("claude --dangerously-skip-permissions")), Some(Level::Full));
}

#[test]
fn a_helper_that_names_no_mode_is_refused_under_a_manager_that_asks_with_the_way_out_in_its_words() {
    let safe = words("claude --permission-mode plan");
    let edits = words("codex --full-auto");
    let asked = asked_by("claude");
    let refusal = verdict_in(asked, "Ada", Some(&safe), None).expect_err("a plain Claude Code is above a Manager that asks");
    // The words of `verdict_in` are what they were; the way out is put in by the one who asks the card (`with_way_out`).
    assert_eq!(refusal, "refused: a worker does not get more power than its Manager: it asked to change files without asking and Ada has less; ask the user to start it");
    let told = with_way_out(refusal.clone(), ["claude"], asked);
    assert!(told.starts_with("refused: a worker does not get more power than its Manager: it asked to change files without asking and Ada has less; "), "{told}");
    assert!(told.contains("--permission-mode plan") && told.contains("manual"), "the way out names the words that start it so: {told}");
    assert!(told.ends_with(", or ask the user to start it"), "and the person is still the last way out: {told}");
    // The Manager that may change files lets it start.
    assert_eq!(verdict_in(asked, "Ada", Some(&edits), None), Ok(()));
    assert_eq!(verdict_in(asked, "Ada", Some(&words("claude")), None), Ok(()), "a Manager that began in auto too");
    // A way out is told only where it was the start's silence that asked: a mode that was named, and another agent's start, are as they were.
    for line in ["claude --permission-mode acceptEdits", "claude --dangerously-skip-permissions", "codex --full-auto"] {
        let asked = asked_by(line);
        let refusal = verdict_in(asked, "Ada", Some(&safe), None).expect_err(line);
        assert_eq!(with_way_out(refusal.clone(), [line], asked), refusal, "{line}");
    }
    // A line that holds both a plain Claude Code and a start that names its mode is told the way out only for the one that asked.
    let both = ["claude --permission-mode plan", "claude"];
    let asked = asked_by_all(both);
    assert_eq!(asked, Level::Edits);
    let refusal = verdict_in(asked, "Ada", Some(&safe), None).expect_err("the plain one is above");
    assert!(with_way_out(refusal.clone(), both, asked).contains("--permission-mode plan"));
    // No refusal is made longer where the helper's start names a mode that is as high as the plain one: the line that names it is no plain start.
    let named = ["claude --permission-mode auto"];
    let asked = asked_by_all(named);
    let refusal = verdict_in(asked, "Ada", Some(&safe), None).expect_err("auto asks for edits");
    assert_eq!(with_way_out(refusal.clone(), named, asked), refusal);
}

#[test]
fn a_hostile_line_with_a_plain_start_in_it_is_still_read_within_bounds() {
    let many = "claude ; ".repeat(1_000);
    assert_eq!(asked_by(&many), Level::Edits);
    let told = with_way_out("refused: x; ask the user to start it".to_string(), [many.as_str()], Level::Edits);
    assert!(told.starts_with("refused: x; ") && told.contains("--permission-mode plan") && told.ends_with(", or ask the user to start it"), "{told}");
}

#[test]
fn the_ampersand_of_a_redirection_is_no_end_of_a_command_and_a_flag_after_it_is_the_agents() {
    // `2>&1`, `>&2`, `<&3` and `&>file` keep their `&` in the word, so what stands after one is still the command's own words, as it is after `> file`: a start in a mode that its flag names.
    for line in [
        "claude 2>&1 --dangerously-skip-permissions",
        "claude >&2 --dangerously-skip-permissions",
        "claude <&3 --dangerously-skip-permissions",
        "claude &>log --dangerously-skip-permissions",
        "claude &>>log --dangerously-skip-permissions",
        "claude --model opus 2>&1 --dangerously-skip-permissions",
        "claude > log --dangerously-skip-permissions",
        "cd src && claude 2>&1 --dangerously-skip-permissions",
    ] {
        assert_eq!(asked_by(line), Level::Full, "{line}");
        assert_eq!(level_by(line), Level::Full, "{line}");
    }
    // A `&` that is no redirection still ends a command, and the flag after it is the next command's own: the start before it is a plain start of Claude Code.
    for line in [
        "claude & ls --dangerously-skip-permissions",
        "claude && ls --dangerously-skip-permissions",
        "claude 2>&1 & ls --dangerously-skip-permissions",
        "claude 2>&1; ls --dangerously-skip-permissions",
        "claude --model opus & ls --dangerously-skip-permissions",
    ] {
        assert_eq!(asked_by(line), Level::Edits, "{line}");
    }
}
