//! What an agent that a person started by hand comes back with after the server is begun again (`SavedAgent::command`).
//!
//! A start line that Cursio typed is kept whole (`Terminal::initial_command`); a program that the person started in a shell has none, and came back as the card's plain
//! line, without the model, the level of thought or the word of power that it was typed with. The program's own words can be read (`procinfo::process_args`, on macOS
//! and Linux), but a line is a bad thing to keep whole: it may hold a key typed inline (`--api-key sk-...`), a prompt, a file, or a setting that holds a secret. So only what
//! the card of the agent already names is kept, each with a value that the card can check (`kept_words`):
//! - the model, with the card's own flag (`VendorSpec::terminal_model_flag`) and a value that is one plain word;
//! - how much it thinks, with the card's flag and one of the levels it names (`TerminalPicks::effort`);
//! - the words of power that the card names (`PowerTable::words`): a word that raises what the agent may do as a switch, and a word that has a value only with the
//!   value that the card names, whole. A word of the card's that names no value may take one of its own (`--add-dir DIR`), so it is kept only where it raises;
//! - the flags that a person types by hand to narrow the agent or to move where it keeps its things (`TerminalPicks::typed`: `pi --tools read`, `omp --profile work`),
//!   each as the card's list says how it is given: a switch as it stands, a flag with a value only with a value that is one plain word, never another flag, a
//!   `key=value` setting (what holds a key is written so) or a long text.
//!
//! Every other word is left out: what the card does not name is not read as a thing to keep, and a key or a prompt is never named. An agent that has nothing named
//! comes back as it did before.

use super::power::{self, Level};
use super::{VendorId, VendorSpec, terminal_picks};

/// How many of the words after the program are read, and how many of them are kept: a line is not read without end.
const READ: usize = 64;
const KEPT: usize = 16;

/// The longest value that is kept for a flag of the card's `typed` list: a folder, a profile or a list of tools is short, and a longer word is not one of them.
const TYPED_VALUE: usize = 200;

/// Whether a word is one that a shell takes as it stands (the characters that `Product::resume_with_args` writes with no quotes): what is kept is never quoted, so that
/// the line it makes is read back to the same words.
fn is_plain(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | ':' | '=' | '@' | ','))
}

/// Whether a word is a value that is kept for a flag of the card's `typed` list: one plain word that is not another flag, not a `key=value` setting and not long.
fn is_a_typed_value(word: &str) -> bool {
    is_plain(word) && !word.starts_with('-') && !word.contains('=') && word.len() <= TYPED_VALUE
}

/// The words after the program of `vendor` in `argv` (what the program was started with, the program first) that the card names, as flag and value, in the order they
/// were typed. Empty where `argv` does not name the agent, or where nothing on it is the card's.
pub fn kept_words(vendor: VendorId, argv: &[String]) -> Vec<String> {
    let Some(at) = argv.iter().position(|word| power::vendor_of(word) == Some(vendor)) else { return Vec::new() };
    let card = vendor.spec();
    let rest = &argv[at + 1..argv.len().min(at + 1 + READ)];
    let mut kept: Vec<String> = Vec::new();
    let mut at = 0;
    while at < rest.len() && kept.len() < KEPT {
        let word = rest[at].as_str();
        // `--flag value` and `--flag=value`: what the flag is, and the value that is given with it (the next word, where there is no `=`).
        let (flag, inline) = match word.split_once('=') {
            Some((flag, value)) if flag.starts_with('-') => (flag, Some(value)),
            _ => (word, None),
        };
        let value = inline.or_else(|| rest.get(at + 1).map(String::as_str));
        // A flag that was kept with its value used the next word too, unless the value was part of the word.
        let words = named_by(card, flag, inline, value);
        at += if words.len() == 2 && inline.is_none() { 2 } else { 1 };
        kept.extend(words);
    }
    kept
}

/// The line that stands for a program that a person typed by hand, in the form that a start line of Cursio's own has (`SavedAgent::command`): the card's program, then the
/// words of `argv` that `kept_words` keeps. None where none are kept, so that the agent comes back as the card's plain line, as it did before.
pub fn typed_line(vendor: VendorId, argv: &[String]) -> Option<String> {
    let words = kept_words(vendor, argv);
    (!words.is_empty()).then(|| format!("{} {}", vendor.spec().tui_binary, words.join(" ")))
}

/// What the card keeps of one flag as it was typed (`flag`, with the value that came after `=` as `inline`, or the next word as `value`): the flag alone, the flag with its
/// value, or nothing.
fn named_by(card: &VendorSpec, flag: &str, inline: Option<&str>, value: Option<&str>) -> Vec<String> {
    let with = |value: &str| vec![flag.to_string(), value.to_string()];
    if card.terminal_model_flag == Some(flag)
        && let Some(model) = value.filter(|model| terminal_picks::is_a_model(model) && is_plain(model))
    {
        return with(model);
    }
    if let Some(effort) = card.terminal_picks.effort.filter(|effort| effort.flag == flag)
        && let Some(given) = value
        && let Some(level) = match effort.key {
            // A general `key=value` flag (Codex's `-c`) is the level's only where the key is the effort's own: the other settings it takes are not named.
            Some(key) => given.strip_prefix(key).and_then(|tail| tail.strip_prefix('=')),
            None => Some(given),
        }
        && effort.levels.iter().any(|known| known.eq_ignore_ascii_case(level))
        && is_plain(given)
    {
        return with(given);
    }
    // A flag may be named by several words of the card (Codex's `-c` and `--sandbox` have a word for each value that matters): the first that is given as it names is the one.
    for named in card.power.words.iter().filter(|named| named.flags.contains(&flag)) {
        match named.value {
            None if inline.is_none() && matches!(named.level, Level::Edits | Level::Full) => return vec![flag.to_string()],
            Some(wanted) if value == Some(wanted) && is_plain(wanted) => return with(wanted),
            _ => {}
        }
    }
    // A flag that a person types by hand, as the card lists it: how many words it takes is the card's to say, so that a flag with a value is never kept without it.
    if let Some(typed) = card.terminal_picks.typed.iter().find(|typed| typed.flag == flag) {
        if !typed.takes_value {
            return if inline.is_none() { vec![flag.to_string()] } else { Vec::new() };
        }
        if let Some(given) = value.filter(|given| is_a_typed_value(given)) {
            return with(given);
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    fn kept(vendor: VendorId, line: &str) -> Vec<String> {
        kept_words(vendor, &argv(line))
    }

    #[test]
    fn the_model_and_the_word_of_power_a_person_typed_are_kept_in_the_order_they_were_typed() {
        assert_eq!(kept(VendorId::Claude, "claude --model opus --dangerously-skip-permissions"), ["--model", "opus", "--dangerously-skip-permissions"]);
        assert_eq!(kept(VendorId::Claude, "/opt/homebrew/bin/claude --dangerously-skip-permissions --model=sonnet"), ["--dangerously-skip-permissions", "--model", "sonnet"]);
        // The level of thought is the card's own flag and one of its levels.
        assert_eq!(kept(VendorId::Claude, "claude --effort high"), ["--effort", "high"]);
        assert_eq!(kept(VendorId::Pi, "pi --thinking low --model anthropic/claude-opus-4-5"), ["--thinking", "low", "--model", "anthropic/claude-opus-4-5"]);
        assert_eq!(kept(VendorId::Codex, "codex --sandbox danger-full-access --ask-for-approval never"), ["--sandbox", "danger-full-access", "--ask-for-approval", "never"]);
    }

    #[test]
    fn a_word_of_power_with_a_value_is_kept_only_with_a_value_that_the_card_names() {
        assert_eq!(kept(VendorId::Claude, "claude --permission-mode bypassPermissions"), ["--permission-mode", "bypassPermissions"]);
        assert_eq!(kept(VendorId::Claude, "claude --permission-mode=bypassPermissions"), ["--permission-mode", "bypassPermissions"]);
        // A mode that narrows is named as well, and is kept: it is what the person had.
        assert_eq!(kept(VendorId::Claude, "claude --permission-mode plan"), ["--permission-mode", "plan"]);
        // A mode that the card does not name, and a flag with no value at the end of the line, are nothing.
        assert!(kept(VendorId::Claude, "claude --permission-mode somethingelse").is_empty());
        assert!(kept(VendorId::Claude, "claude --permission-mode").is_empty());
    }

    #[test]
    fn a_word_of_the_card_that_may_take_a_value_of_its_own_is_never_kept_without_it() {
        // `--add-dir DIR` is named by Claude's card without a value (it raises nothing): kept alone, it would take the next flag of the line for its folder.
        assert!(kept(VendorId::Claude, "claude --add-dir /work/other --model opus").iter().all(|word| word != "--add-dir"));
        assert_eq!(kept(VendorId::Claude, "claude --add-dir /work/other --model opus"), ["--model", "opus"]);
        assert!(kept(VendorId::Claude, "claude --allowedTools Bash Read").is_empty());
        // A card that lists the flag with how it is given keeps it with its value, and never without it: left alone it would take `--model` for its folder.
        assert_eq!(kept(VendorId::Codex, "codex --add-dir /work/other --model gpt-5.5"), ["--add-dir", "/work/other", "--model", "gpt-5.5"]);
        assert_eq!(kept(VendorId::Codex, "codex --add-dir --model gpt-5.5"), ["--model", "gpt-5.5"]);
        assert!(kept(VendorId::Codex, "codex --add-dir").is_empty());
    }

    #[test]
    fn what_a_person_typed_to_narrow_an_agent_or_to_move_its_home_comes_back_with_it() {
        // The flags of the row: pi's restriction and home flags, omp's profile and tools, Codex's folders and profile.
        assert_eq!(kept(VendorId::Pi, "pi --tools read --agent-dir /work/pi-home"), ["--tools", "read", "--agent-dir", "/work/pi-home"]);
        assert_eq!(kept(VendorId::Pi, "pi --tools=read,grep,find -e ./ext.ts --no-extensions -ne --no-tools"), ["--tools", "read,grep,find", "-e", "./ext.ts", "--no-extensions", "-ne", "--no-tools"]);
        assert_eq!(kept(VendorId::Omp, "omp --profile=work --no-tools --add-dir /a --add-dir /b"), ["--profile", "work", "--no-tools", "--add-dir", "/a", "--add-dir", "/b"]);
        assert_eq!(kept(VendorId::Codex, "codex --cd /work/x --search --profile strict --model gpt-5.5"), ["--cd", "/work/x", "--search", "--profile", "strict", "--model", "gpt-5.5"]);
        // The words of a prompt that follow a switch are the prompt's, and never its value.
        assert_eq!(kept(VendorId::Pi, "pi --no-tools list the files"), ["--no-tools"]);
        assert_eq!(typed_line(VendorId::Pi, &argv("/usr/local/bin/pi --tools read")).as_deref(), Some("pi --tools read"));
    }

    #[test]
    fn a_flag_of_the_typed_list_is_kept_only_with_a_value_that_is_a_name_or_a_path() {
        let long = "x".repeat(TYPED_VALUE + 1);
        let one = |words: &[&str]| kept_words(VendorId::Pi, &words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
        // Another flag, a setting that is written `key=value`, text with spaces or a shell's own marks, a word that is too long, and no word at all.
        assert!(one(&["pi", "--tools"]).is_empty());
        assert!(one(&["pi", "--tools", "-t"]).is_empty());
        assert!(one(&["pi", "-e", "KEY=sk-SECRET-1"]).is_empty());
        assert!(one(&["pi", "--agent-dir", "my folder"]).is_empty());
        assert!(one(&["pi", "--agent-dir", "$HOME/x"]).is_empty());
        assert!(one(&["pi", "--tools", &long]).is_empty());
        // A switch that is given a value is not the card's switch.
        assert!(one(&["pi", "--no-tools=1"]).is_empty());
        // What the card does not list is not kept, whatever it looks like: a key, the prompts, the mode that ends a screen.
        assert!(one(&["pi", "--api-key", "abc", "--system-prompt", "be-terse", "--append-system-prompt", "x", "--mode", "rpc", "--print", "--export", "f.html"]).is_empty());
    }

    #[test]
    fn every_flag_of_a_typed_list_is_kept_as_the_card_says_and_is_never_a_flag_that_the_window_owns() {
        for vendor in crate::vendors::all() {
            let spec = vendor.spec();
            let typed = spec.terminal_picks.typed;
            // A word of power that names no value and raises nothing (`--add-dir`, `--search`) is the one kind that a typed list may repeat: the list is what says how it is given.
            let raising = spec.power.words.iter().filter(|named| named.value.is_some() || !matches!(named.level, Level::Safe)).flat_map(|named| named.flags.iter().copied());
            let owned: Vec<&str> = spec.terminal_model_flag.into_iter().chain(spec.terminal_picks.effort.map(|effort| effort.flag)).chain(raising).collect();
            for (at, flag) in typed.iter().enumerate() {
                assert!(flag.flag.starts_with('-') && is_plain(flag.flag), "{}: {}", spec.key, flag.flag);
                assert!(typed[..at].iter().all(|before| before.flag != flag.flag), "{}: {} is listed twice", spec.key, flag.flag);
                assert!(!owned.contains(&flag.flag), "{}: {} is the model's, the level's or a word of power already", spec.key, flag.flag);
                assert!(!matches!(flag.flag, "--resume" | "-r" | "--session" | "--continue" | "-c" | "--fork" | "--acp" | "--mode" | "--print" | "-p" if *vendor != VendorId::Codex), "{}: {}", spec.key, flag.flag);
                let mut line = vec![spec.tui_binary.to_string(), flag.flag.to_string()];
                if flag.takes_value {
                    line.push("a-value_1.5:x/y,z@w".to_string());
                }
                let words = kept_words(*vendor, &line);
                assert_eq!(words, line[1..], "{}: {}", spec.key, flag.flag);
                // The words come back through the line of a resume as they were typed, and the session flags that the line has are the only ones taken out.
                let Ok(product) = crate::sessions::Product::try_from(*vendor) else { continue };
                let mut retyped: Vec<String> = vec![spec.tui_binary.to_string()];
                retyped.extend(words.iter().cloned());
                assert_eq!(product.preserve_native_args(&retyped), words, "{}: {}", spec.key, flag.flag);
            }
        }
    }

    #[test]
    fn a_key_typed_on_the_line_is_never_kept() {
        let secret = "sk-ant-SECRET-0123456789";
        let line = format!(
            "claude --api-key {secret} --token={secret} -e API_KEY={secret} --settings {{\"env\":{{\"ANTHROPIC_API_KEY\":\"{secret}\"}},\"permissions\":{{\"defaultMode\":\"bypassPermissions\"}}}} \
             --mcp-config {secret} --model opus explain {secret} to me"
        );
        let words = kept(VendorId::Claude, &line);
        assert_eq!(words, ["--model", "opus"], "only what the card names, with the value the card can check");
        assert!(!words.iter().any(|word| word.contains("SECRET")), "{words:?}");
    }

    #[test]
    fn a_setting_that_holds_a_secret_is_dropped_whole() {
        // Codex's `-c` takes any `key=value`; only its effort key with one of the levels, and the settings that its card names as raising it, are the card's.
        // Mended to the new fact: the card's levels now end in `max` and `ultra`, so the word here that is no level is `turbo`.
        let secret = "sk-SECRET-9876";
        let words = kept(VendorId::Codex, &format!("codex -c model_providers.mine.api_key={secret} -c model_reasoning_effort=high -c model_reasoning_effort=turbo --model gpt-5.5"));
        assert_eq!(words, ["-c", "model_reasoning_effort=high", "--model", "gpt-5.5"]);
        assert!(!words.iter().any(|word| word.contains("SECRET")), "{words:?}");
        assert_eq!(kept(VendorId::Codex, "codex -c sandbox_mode=danger-full-access"), ["-c", "sandbox_mode=danger-full-access"]);
        // A word that holds the card's setting and more is not the card's word.
        let more = kept(VendorId::Codex, &format!("codex -c sandbox_mode=danger-full-access,key={secret}"));
        assert!(more.is_empty(), "{more:?}");
    }

    #[test]
    fn a_value_that_is_not_one_plain_word_is_no_model() {
        for bad in ["-x", "default", "two words", "quoted'one", "$(id)", "a;b", "", "opus[1m]"] {
            let line = vec!["claude".to_string(), "--model".to_string(), bad.to_string()];
            assert!(kept_words(VendorId::Claude, &line).is_empty(), "{bad:?}");
        }
        // A model that is named with a path or a version stays.
        assert_eq!(kept(VendorId::OpenCode, "opencode --model anthropic/claude-sonnet-4-5@20250929"), ["--model", "anthropic/claude-sonnet-4-5@20250929"]);
    }

    #[test]
    fn the_words_of_another_agent_are_not_this_ones() {
        assert!(kept(VendorId::Codex, "claude --model opus --dangerously-skip-permissions").is_empty());
        assert!(kept(VendorId::Claude, "something-else --model opus").is_empty());
        assert!(kept(VendorId::Claude, "").is_empty());
    }

    #[test]
    fn no_card_keeps_a_key_a_prompt_or_a_file_whatever_the_line_is() {
        let secret = "sk-SECRET-555";
        for vendor in crate::vendors::all() {
            let spec = vendor.spec();
            let line = format!("{} --api-key {secret} --token={secret} -e KEY={secret} --prompt hello-{secret} --append-system-prompt {secret} {secret} --file /etc/{secret}", spec.tui_binary);
            let words = kept(*vendor, &line);
            assert!(!words.iter().any(|word| word.contains("SECRET")), "{}: {words:?}", spec.key);
            assert!(words.is_empty(), "{}: nothing of that line is named by the card: {words:?}", spec.key);
        }
    }

    #[test]
    fn what_is_kept_is_one_plain_word_each_so_that_the_line_is_read_back_to_the_same_words() {
        for vendor in crate::vendors::all() {
            let spec = vendor.spec();
            let mut line = vec![spec.tui_binary.to_string()];
            for flag in spec.terminal_model_flag.into_iter().chain(spec.terminal_picks.effort.map(|effort| effort.flag)) {
                line.extend([flag.to_string(), "plain-value_1.5:x/y@z".to_string()]);
            }
            for named in spec.power.words {
                line.extend(named.flags.iter().take(1).map(|flag| flag.to_string()));
                line.extend(named.value.map(str::to_string));
            }
            let words = kept_words(*vendor, &line);
            let names_one = spec.terminal_model_flag.is_some() || spec.power.words.iter().any(|named| named.value.is_some() || matches!(named.level, Level::Edits | Level::Full));
            assert!(!names_one || !words.is_empty(), "{}: the card names words, and they are kept", spec.key);
            for word in words {
                assert!(is_plain(&word), "{}: {word:?}", spec.key);
            }
        }
    }

    #[test]
    fn the_line_that_is_kept_is_the_program_and_its_words_and_a_resume_line_is_made_of_them() {
        for vendor in crate::vendors::all() {
            let Ok(product) = crate::sessions::Product::try_from(*vendor) else { continue };
            let spec = vendor.spec();
            let Some(model) = spec.terminal_model_flag else { continue };
            // The words of a session that the person went back to by hand are never kept: the window knows which session it is.
            let line = typed_line(*vendor, &argv(&format!("{} {model} some-model --resume old-session", spec.tui_binary))).expect(spec.key);
            assert_eq!(line, format!("{} {model} some-model", spec.tui_binary));
            let words: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(product.preserve_native_args(&words), [model, "some-model"], "{}: the program is dropped, the words stay", spec.key);
        }
        assert_eq!(typed_line(VendorId::Claude, &argv("claude")), None, "a program with nothing the card names comes back as the card's plain line");
    }

    #[test]
    fn a_line_without_end_is_read_to_a_bound_and_kept_to_a_bound() {
        let mut line = vec!["claude".to_string()];
        for _ in 0..10_000 {
            line.extend(["--model".to_string(), "opus".to_string()]);
        }
        assert_eq!(kept_words(VendorId::Claude, &line).len(), KEPT);
        // What is past the words that are read is not asked of the card at all.
        let mut late = vec!["claude".to_string()];
        late.extend(std::iter::repeat_n("x".to_string(), READ));
        late.extend(["--model".to_string(), "opus".to_string()]);
        assert!(kept_words(VendorId::Claude, &late).is_empty());
    }

    #[test]
    fn a_value_that_follows_an_unknown_flag_is_a_word_of_the_line_and_never_a_flag_of_the_card() {
        // `--verbose /x` is not named by the card: the next word is read as a word of its own, and `--model` after it is the card's.
        assert_eq!(kept(VendorId::Pi, "pi --verbose /somewhere --model sonnet"), ["--model", "sonnet"]);
        // A flag that the card lists as taking a value and is left without one is nothing: it would take the next flag of the line for its value.
        assert_eq!(kept(VendorId::Pi, "pi --tools --model sonnet"), ["--model", "sonnet"]);
        assert!(kept(VendorId::Claude, "claude --tools read -e ./extension.ts").is_empty(), "a card that lists none keeps none");
    }
}
