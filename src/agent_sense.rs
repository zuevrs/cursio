//! Telling that a program Cursio does not know by name is a coding agent.
//!
//! Cursio knows dozens of agents by their command. Others (a new one, one the
//! user wrote, one under another name) are found from what is on their
//! screen while they work: the line that says how to interrupt them, how much
//! of the context is used, the words they ask for a permission with. One such
//! sign is not enough, since a build can say "to interrupt" too; a few
//! together, seen again and again, are.
//!
//! The answer is only ever a suggestion. A pane that seems to run an agent
//! says so and offers to follow it; nothing is added to the config unless the
//! user says yes.

/// Programs that are never taken for an agent, whatever their screen says:
/// they carry another program (and show its screen), or are an editor, a
/// pager, a monitor, a shell of another kind, or a tool of the build.
const NEVER: &[&str] = &[
    // They carry other programs, whose screens they show.
    "ssh", "mosh", "mosh-client", "tmux", "screen", "zellij", "docker", "podman", "kubectl", "sudo",
    "su", "doas", "script", "nix", "nix-shell", "devbox", "watch", "env", "nohup", "time", "exec",
    "login", "telnet", "nc", "socat", "reptyr", "cursio",
    // Editors, pagers and monitors.
    "vim", "nvim", "vi", "view", "nano", "emacs", "micro", "hx", "helix", "kak", "less", "more", "man",
    "most", "bat", "htop", "btop", "top", "glances", "nvtop", "ncdu", "mc", "ranger", "yazi", "lf",
    "nnn", "fzf", "lazygit", "lazydocker", "tig", "k9s", "gitui", "zed",
    // Interpreters and prompts of databases.
    "python", "python3", "node", "ruby", "irb", "lua", "perl", "php", "psql", "mysql", "sqlite3",
    "redis-cli", "mongosh", "ghci", "julia", "bun", "deno", "java", "swift", "erl", "iex", "ipython",
    // Builds and the tools around them.
    "cargo", "rustc", "rustup", "npm", "pnpm", "yarn", "npx", "make", "just", "go", "gradle", "mvn",
    "cmake", "ninja", "brew", "pip", "pip3", "uv", "git", "gh", "curl", "wget", "ping", "tail", "cat",
    "ls", "xcodebuild", "swiftc", "clang", "gcc", "tsc", "vite", "webpack", "pytest", "jest",
];

/// Whether a program is one that is never taken for an agent.
pub fn never(program: &str) -> bool {
    let name = program.trim_start_matches('-').to_ascii_lowercase();
    // `python3.12`, `node18`: the same program with a version.
    let bare = name.trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == '.');
    NEVER.contains(&name.as_str()) || NEVER.contains(&bare)
}

/// Whether a program has a name that can be put in the config and found
/// again: the name of a file, as it is typed.
pub fn teachable(program: &str) -> bool {
    !program.is_empty()
        && program.len() <= 64
        && !program.starts_with('-')
        && program
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '+'))
}

/// What an agent says while it works, to be interrupted.
const INTERRUPT: &[&str] = &[
    "to interrupt",
    "esc to interrupt",
    "press esc to interrupt",
    "esc interrupt",
    "esc to cancel,",
    "esc to cancel",
    "esc to stop",
    "ctrl+c to interrupt",
    "ctrl+c to cancel",
    "ctrl+c to stop",
    "ctrl-c to stop",
    "to stop generating",
    "to cancel request",
];

/// The words an agent asks for a permission with.
const ASK: &[&str] = &[
    "allow once",
    "allow always",
    "always allow",
    "allow this",
    "allow all edits",
    "allow tool",
    "approve tool",
    "deny (esc)",
    "don't ask again",
    "do you want to proceed",
    "do you want to make this edit",
    "do you want to create",
    "approve this",
    "yes, allow",
];

/// What is in the lines of keys and commands that agents show.
const CONTROLS: &[&str] = &[
    "? for shortcuts",
    "shift+tab",
    "shift+tab to cycle",
    "accept edits",
    "bypass permissions",
    "auto-accept",
    "plan mode",
    "yolo",
    "/help",
    "/model",
    "/compact",
    "/clear",
    "/init",
    "/resume",
    "/status",
    "/mcp",
    "/permissions",
    "/login",
    "ctrl+t",
    "ctrl+o",
    "ctrl+p commands",
    "@file",
    "@path",
    "type your message",
    "ask anything",
];

/// Whether the screen counts tokens or the context that is left.
fn shows_usage(text: &str) -> bool {
    if text.contains("context left") || text.contains("% context") || text.contains("context used") {
        return true;
    }
    for (at, _) in text.match_indices("token") {
        // "12.3k tokens", "↑ 800 tokens": a number just before it.
        let before = text[..at].trim_end();
        let ends_like_a_number = before.chars().next_back().is_some_and(|ch| ch.is_ascii_digit() || matches!(ch, 'k' | 'm'));
        if ends_like_a_number && before.chars().rev().take(8).any(|ch| ch.is_ascii_digit()) {
            return true;
        }
        // "tokens: 3.2k": a number just after it.
        let after = text[at..].trim_start_matches(|ch: char| ch.is_ascii_alphabetic());
        if let Some(rest) = after.strip_prefix(':')
            && rest.trim_start().chars().next().is_some_and(|ch| ch.is_ascii_digit())
        {
            return true;
        }
    }
    false
}

/// How much of an agent a screen shows: whether it is one is a matter of a
/// few signs together, since any of them alone is said by other programs.
pub fn looks_like_agent(screen: &str) -> bool {
    let text = screen.to_lowercase();
    let mut points = 0;
    // What it says while it works, to stop it, is the surest sign.
    if INTERRUPT.iter().any(|phrase| text.contains(phrase)) {
        points += 2;
    }
    // A permission is asked for in more than one phrase: the more of them,
    // the surer.
    points += ASK.iter().filter(|phrase| text.contains(**phrase)).count().min(3);
    if shows_usage(&text) {
        points += 1;
    }
    if CONTROLS.iter().filter(|phrase| text.contains(**phrase)).count() >= 2 {
        points += 1;
    }
    points >= 3
}

// ---- how an agent that is known by name is, from its screen -----------------

/// What a screen shows of how an agent is, when it shows anything. It is what
/// Cursio goes by for an agent that does not say how it is (its hooks are not
/// there, or it began before they were).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The line that says how to stop it: it is at work.
    Working,
    /// A permission, or a choice, is on the screen: it waits for the user.
    Asking,
}

/// More of what agents ask with. Of a program that is known to be an agent
/// one sign is enough, where for a program that is not known it is not.
const ASKED: &[&str] = &[
    "would you like to proceed",
    "would you like to run",
    "yes, proceed",
    "allow for this session",
    "allow tool",
    "approve tool",
    "deny (esc)",
    "enter to select",
    "ready to code?",
    // Cursor's agent: the line over a command it wants to run, and its choices.
    "waiting for approval",
    "run (once)",
    "add to allowlist",
    // Pages of a first run that wait for a choice: every page of Antigravity's ends with the same line of keys (`↑/↓ Navigate · enter Confirm`), its sign-in
    // menu is headed `Select login method:`, and Codex offers a newer version on its own screen before it works.
    "enter confirm",
    "select login method",
    "skip until next version",
    // The line of keys under the boxes of Claude Code (`Enter to confirm · Esc to cancel`) and of Droid (`Enter to confirm · Esc to exit`): a box that waits for Enter. It is said
    // before `esc to cancel` is taken for the line of a turn at work, which it is not here.
    "enter to confirm",
];

/// The question that an agent asks of a folder it has not met, before it works there: what it lets run is the folder's own hooks, rules and servers, so the
/// answer is the person's. Devin and Grok word it each their way (Codex's is Grok's, with numbers), Gemini CLI asks it of the files in the folder (the words of a
/// real 0.68.0), Claude Code of today asks whether the folder is a project that the person made or trusts (the words of a real
/// 2.1: its offers are `No, exit`, under its cursor, and `Yes, I trust this folder`, with no numbers), Droid titles its box with it, Antigravity asks it of the project and
/// Cursor Agent stops at a screen with a title that says it is needed. A longer phrase stands before the shorter one it contains, so that the question is given whole. It is
/// read of a program that is known to be an agent (`seen`) and is never a sign that a program is one (`looks_like_agent`): a script may well ask whether you trust a directory.
const TRUST: &[&str] = &[
    "do you trust the authors of this directory?",
    "do you trust the contents of this directory?",
    "do you trust the contents of this project?",
    "do you trust the files in this folder?",
    "do you trust this folder?",
    "is this a project you created or one you trust?",
    "trust this folder?",
    "workspace trust required",
];

/// The words of the question of trust that a line asks, as the line has them (a mark may stand before them: Devin draws `✱ `), or `None` for a line that asks no such thing.
pub fn asks_trust(line: &str) -> Option<&str> {
    // Compared byte by byte with no case, so that asking it of every line of a screen makes no copy of any: the words are ASCII, so what matches starts and ends where a character does.
    let bytes = line.as_bytes();
    TRUST.iter().find_map(|words| {
        let at = bytes.windows(words.len()).position(|window| window.eq_ignore_ascii_case(words.as_bytes()))?;
        line.get(at..at + words.len())
    })
}

/// How many of the last lines of the screen are what the agent's own bar and
/// dialogs are: what is said above them is the conversation, which may well
/// say "esc to interrupt" without being at work.
const BOTTOM: usize = 14;

/// What the screen of an agent that is known to be one shows of how it is.
/// A question comes before work: while it waits, the line that says it works
/// can still be on the screen.
pub fn seen(screen: &str) -> Option<Seen> {
    let lines: Vec<&str> = screen.lines().filter(|line| !line.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(BOTTOM);
    let text = lines[start..].join("\n").to_lowercase();
    if ASK.iter().chain(ASKED).chain(TRUST).any(|phrase| text.contains(phrase)) {
        return Some(Seen::Asking);
    }
    INTERRUPT.iter().any(|phrase| text.contains(phrase)).then_some(Seen::Working)
}

/// The most characters of a question that the rail is given: it says one line of it and cuts that to the room it has, so more is never read.
const QUESTION_MOST: usize = 200;

/// The words that the screen of an agent that asks (`seen` says `Asking`) asks with, for the rail to say them beside its sign that the pane waits: the question of the menu that the
/// screen draws (`menu::find` of the screen with its marks, as `Terminal::screen_text_marked` gives it), made one line. Nothing where the screen draws no menu, or a menu with no question
/// of its own: the sign says that much alone.
pub fn question(marked: &str) -> Option<String> {
    let question = crate::menu::find(marked)?.question?;
    let line = question.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then(|| crate::graphemes::head(&line, QUESTION_MOST).to_string())
}

/// How many times in a row a program has to look like an agent for Cursio to
/// say so, and the most it keeps: a program that stops looking like one is
/// forgotten after a few looks.
const NEEDED: u8 = 2;
const MOST: u8 = 4;

/// What one pane has looked like, look after look.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sense {
    program: Option<String>,
    votes: u8,
    /// Whether the screen looked like an agent's at the last look, for a look at a screen that has printed nothing since (`look_as`).
    last: Option<bool>,
}

impl Sense {
    /// Looks at the pane once more: the program that is in front, when it is
    /// one that could be an agent (else `None`), and a way to get its screen,
    /// asked for only when it is needed. Whether what is said of the pane
    /// changed is the answer.
    #[cfg(test)]
    pub fn look(&mut self, program: Option<&str>, screen: impl FnOnce() -> String) -> bool {
        self.look_as(program, false, screen)
    }

    /// `look`, with whether the screen is the one that the last look saw (it has printed nothing since): then what that look made of it is taken again, the same
    /// vote as a second reading would give, and the screen is not asked for. A look at a program that was not looked at before reads the screen all the same.
    pub fn look_as(&mut self, program: Option<&str>, unchanged: bool, screen: impl FnOnce() -> String) -> bool {
        let before = self.seems().map(str::to_string);
        match program {
            None => *self = Sense::default(),
            Some(program) => {
                if self.program.as_deref() != Some(program) {
                    *self = Sense { program: Some(program.to_string()), votes: 0, last: None };
                }
                let like = match self.last {
                    Some(last) if unchanged => last,
                    _ => looks_like_agent(&screen()),
                };
                self.last = Some(like);
                if like {
                    self.votes = (self.votes + 1).min(MOST);
                } else {
                    self.votes = self.votes.saturating_sub(1);
                }
            }
        }
        before.as_deref() != self.seems()
    }

    /// The program, when it has looked like an agent for a while.
    pub fn seems(&self) -> Option<&str> {
        self.program.as_deref().filter(|_| self.votes >= NEEDED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Claude Code shows while it works.
    const CLAUDE_WORKING: &str = "\
● I'll look at the tests first.

✻ Pondering… (12s · ↑ 1.2k tokens · esc to interrupt)

────────────────────────────────────────────────
> 
────────────────────────────────────────────────
  ⏵⏵ accept edits on (shift+tab to cycle)
";

    /// Codex at work.
    const CODEX_WORKING: &str = "\
• Working (3s • esc to interrupt)

› Find and fix a bug in @filename

  ⏎ send   ⌃J newline   ⌃T transcript   ⌃C quit                100% context left
";

    /// Gemini CLI at work.
    const GEMINI_WORKING: &str = "\
⠏ Thinking… (esc to cancel, 7s)

 > Type your message or @path/to/file
 ~/code/app      no sandbox (see /docs)      gemini-2.5-pro (98% context left)
";

    /// OpenCode at work.
    const OPENCODE_WORKING: &str = "\
  ┃  Fix the failing test
  ┃
     ▣  Build · big-model

  ┃  Ask anything...
  ┃  tab agents  ctrl+p commands                                 esc interrupt
  Context
  12,345 tokens
  6% used
";

    /// Cursor's agent at work, and asking before it runs a command.
    const CURSOR_WORKING: &str = "\
  ⬢ Reading src/main.rs

  → Add a test for the parser

 ⬡ Generating... 14s · 1.2k tokens
 ctrl+c to stop

 Auto · /model · /help
";
    const CURSOR_ASKING: &str = "\
 $ rm -rf build

 Waiting for approval...

 → Run (once) (y)
   Add to allowlist (tab)
   Skip & tell the agent what to do instead (esc or n)
";

    /// A permission, asked as agents do.
    const ASKING: &str = "\
 Bash command

   rm -rf build

 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again for rm commands in /code
   3. No, and tell Claude what to do differently (esc)
";

    #[test]
    fn what_agents_show_while_they_work_is_taken_for_one() {
        assert!(looks_like_agent(CLAUDE_WORKING));
        assert!(looks_like_agent(CODEX_WORKING));
        assert!(looks_like_agent(GEMINI_WORKING));
        assert!(looks_like_agent(OPENCODE_WORKING));
    }

    #[test]
    fn a_permission_with_its_choices_is_taken_for_one_with_one_more_sign() {
        // By itself it is two phrases, and not enough.
        assert!(!looks_like_agent(ASKING));
        // With the line that says what it costs, it is.
        assert!(looks_like_agent(&format!("{ASKING}\n 3.4k tokens · 41% context left\n")));
        // And with more of the words of a permission, it is.
        assert!(looks_like_agent(&format!("{ASKING}\n Allow once   Allow always   Reject\n")));
    }

    #[test]
    fn an_agent_that_is_known_is_seen_at_work_or_asking_from_one_sign() {
        assert_eq!(seen(CLAUDE_WORKING), Some(Seen::Working));
        assert_eq!(seen(CODEX_WORKING), Some(Seen::Working));
        assert_eq!(seen(GEMINI_WORKING), Some(Seen::Working));
        assert_eq!(seen(OPENCODE_WORKING), Some(Seen::Working));
        assert_eq!(seen(ASKING), Some(Seen::Asking));
        // Cursor's agent says how to stop it, and asks in its own words.
        assert_eq!(seen(CURSOR_WORKING), Some(Seen::Working));
        assert_eq!(seen(CURSOR_ASKING), Some(Seen::Asking));
        // Codex asks in its own words, and OpenCode with its own buttons.
        assert_eq!(
            seen("  Would you like to run the following command?\n\n  $ cargo test\n\n› 1. Yes, proceed (y)\n  2. No, and tell Codex what to do differently (esc)"),
            Some(Seen::Asking)
        );
        assert_eq!(seen("  Permission required\n  Allow once   Allow always   Reject"), Some(Seen::Asking));
        // A question comes before work: both are on the screen for a moment.
        assert_eq!(seen(&format!("{CLAUDE_WORKING}\n{ASKING}")), Some(Seen::Asking));
    }

    /// The question that Devin and Grok ask on their own screens before they work in a folder they have not met (Codex's is the same words of Grok's).
    #[test]
    fn the_question_of_trust_in_a_folder_is_an_ask_for_an_agent_that_is_known_and_no_sign_of_one_to_a_program_that_is_not() {
        let devin = "\n ✱ Do you trust the authors of this directory?\n\n /work/app\n\n ❭ 1 Yes, trust\n   2 No, exit\n\n ↑↓ select · ↵ confirm · esc cancel\n";
        let grok = "\n   Do you trust the contents of this directory?\n   /work/app\n\n   Yes, proceed                 y\n   No, quit                     n\n";
        for screen in [devin, grok] {
            assert_eq!(seen(screen), Some(Seen::Asking), "{screen}");
            assert!(!looks_like_agent(screen), "one question of trust is no sign that a program is an agent: {screen}");
        }
        // The same words a little lower or higher are the same question, and a question of another thing is not one.
        assert_eq!(seen("DO YOU TRUST THE CONTENTS OF THIS DIRECTORY?"), Some(Seen::Asking));
        for line in ["Do you trust me?", "Do you trust the contents of this file?", "Trust /work/app?", "I do trust the authors of this directory."] {
            assert_eq!(seen(line), None, "{line}");
        }
        // Said above the bottom of the screen, it is the conversation's, as every sign is.
        let mut said = String::from("Do you trust the contents of this directory?\n");
        for line in 0..BOTTOM + 2 {
            said.push_str(&format!("line {line} of the answer\n"));
        }
        assert_eq!(seen(&said), None);
    }

    /// The pages of a first run that wait for a choice, which a pane that has said nothing yet would otherwise show with no sign on its tab.
    #[test]
    fn the_pages_of_a_first_run_that_wait_for_a_choice_make_the_tab_say_that_the_pane_waits() {
        for screen in [
            "  [Next]\n  \u{2191}/\u{2193} Navigate \u{b7} enter Confirm\n                          Gemini 3.1 Pro \u{b7} low\n",
            " Welcome to the Antigravity CLI. You are currently not signed in.\n\n Select login method:\n\n > 1. Google OAuth\n   2. Use a Google Cloud project\n",
            "  Update available \u{b7} 0.166.0 \u{2192} 0.167.0\n\n\u{203a} 1. Update now\n  2. Skip\n  3. Skip until next version\n\n  Press enter to continue\n",
        ] {
            assert_eq!(seen(screen), Some(Seen::Asking), "{screen}");
        }
        // Antigravity's screen that is ready for a message says none of it.
        assert_eq!(seen("> half typed again\n\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\n                      Gemini 3.1 Pro \u{b7} low\n"), None);
    }

    /// The question of trust: Droid, Gemini CLI, Antigravity and Cursor Agent ask it in their own words, the tab of such a pane says that it waits, and the question is given whole.
    #[test]
    fn the_question_of_trust_in_the_words_of_droid_gemini_antigravity_and_cursor_is_an_ask_too() {
        for (line, whole) in [
            ("  Trust this folder?", "Trust this folder?"),
            ("  Do you trust this folder?", "Do you trust this folder?"),
            ("  Do you trust the contents of this project?", "Do you trust the contents of this project?"),
            ("  Workspace Trust Required", "Workspace Trust Required"),
        ] {
            assert_eq!(seen(line), Some(Seen::Asking), "{line}");
            assert_eq!(asks_trust(line), Some(whole), "{line}");
            assert!(!looks_like_agent(line), "{line}");
        }
        // An offer of the question is not the question: it stays on the screen after the question has gone up.
        for line in ["  1. Trust this folder", "  Do you trust this person?", "  Trust this folder", "  The workspace is trusted"] {
            assert_eq!(seen(line), None, "{line}");
        }
    }

    /// The first question of Claude Code 2.1 in a folder it has not met, as a real run drew it (no numbers, the cursor on `No, exit`), and the question of a real Gemini CLI 0.68.0. The line of keys under
    /// Claude's box says `Esc to cancel`, which is also what a turn at work says, so the tab of this pane said that it worked while it waited for the person.
    #[test]
    fn the_first_question_of_claude_code_and_gemini_cli_in_a_new_folder_makes_the_tab_say_that_the_pane_waits() {
        let claude = "\
────────────────────────────────────────────────────────────
 Accessing workspace:

 /tmp

 Quick safety check: Is this a project you created or one you trust?

 Claude Code'll be able to read, edit, and execute files here.

 Security guide

 ❯ No, exit
   Yes, I trust this folder

 Enter to confirm · Esc to cancel
";
        assert_eq!(seen(claude), Some(Seen::Asking));
        assert!(!looks_like_agent(claude));
        assert_eq!(asks_trust("  Quick safety check: Is this a project you created or one you trust?"), Some("Is this a project you created or one you trust?"));
        let gemini = " Do you trust the files in this folder?\n\n ● 1. Trust folder (app)\n   2. Trust parent folder (work)\n   3. Don't trust\n";
        assert_eq!(seen(gemini), Some(Seen::Asking));
        assert_eq!(asks_trust(" Do you trust the files in this folder?"), Some("Do you trust the files in this folder?"));
        // Any other box of Claude Code waits for Enter too; a turn at work stays work, and a line that only says the word is no question.
        assert_eq!(seen(" Select model\n\n ❯ Default (recommended)\n   Opus\n\n Enter to confirm · Esc to cancel\n"), Some(Seen::Asking));
        assert_eq!(seen(CLAUDE_WORKING), Some(Seen::Working));
        assert_eq!(asks_trust(" Is this a project you trust?"), None);
    }

    #[test]
    fn an_agent_that_is_at_rest_shows_nothing() {
        let resting = "\
● Done. The tests pass.

────────────────────────────────────────────────
> 
────────────────────────────────────────────────
  ? for shortcuts
";
        assert_eq!(seen(resting), None);
        assert_eq!(seen(""), None);
        assert_eq!(seen("$ ls\nREADME.md\n$ "), None);

        // Grok, omp, pi and dsh working and asking lines.
        assert_eq!(seen("Thinking... (esc to interrupt)\n> \n"), Some(Seen::Working));
        assert_eq!(seen("Working (press esc to interrupt)\n> \n"), Some(Seen::Working));
        assert_eq!(seen("Generating (ctrl+c to interrupt)\n> \n"), Some(Seen::Working));
        assert_eq!(seen("Running (ctrl+c to cancel)\n> \n"), Some(Seen::Working));
        assert_eq!(seen("Approve tool: bash\nDeny (Esc)\n"), Some(Seen::Asking));
        assert_eq!(seen("Allow tool bash?\nWaiting for approval\n"), Some(Seen::Asking));
    }

    #[test]
    fn only_the_bottom_of_the_screen_is_the_agents_own() {
        // What was said earlier in the conversation is not what it does now.
        let mut said = String::from("The line that reads (esc to interrupt) is what Claude shows.\nDo you want to proceed? is its question.\n");
        for line in 0..BOTTOM + 2 {
            said.push_str(&format!("line {line} of the answer\n"));
        }
        said.push_str("> \n  ? for shortcuts\n");
        assert_eq!(seen(&said), None);
        // The same lines at the bottom are.
        assert_eq!(seen("some text\n(esc to interrupt)\n> \n"), Some(Seen::Working));
    }

    #[test]
    fn what_other_programs_show_is_not() {
        let build = "\
   Compiling serde v1.0.219
   Compiling tokio v1.45.0
    Building [=======================>   ] 312/340: tokio
";
        let log = "\
commit 6ef3130 (HEAD -> main)
Author: Someone <someone@example.com>

    Add the thing that interrupts the other thing

    It says how many tokens there are: 12 tokens.
";
        let pager = "\
SSH(1)                  General Commands Manual                 SSH(1)

NAME
     ssh – OpenSSH remote login client
(press h for help or q to quit)
";
        let compose = "\
[+] Running 2/2
 ✔ Container db   Started
 ✔ Container web  Started
Attaching to db, web
Gracefully stopping... (press Ctrl+C again to force)
";
        let repl = "\
Python 3.12.4 (main, Jun  6 2024, 18:26:44)
>>> help
Type help() for interactive help, or help(object) for help about object.
>>> 
";
        for screen in [build, log, pager, compose, repl, "", "$ ls\nREADME.md  src\n$ "] {
            assert!(!looks_like_agent(screen), "{screen}");
        }
    }

    #[test]
    fn a_word_that_is_one_of_the_signs_is_not_one_by_itself() {
        // "to interrupt" and "tokens" are said by many; neither is enough.
        assert!(!looks_like_agent("press ctrl+c to interrupt the build"));
        assert!(!looks_like_agent("this file has 120 tokens"));
        assert!(!looks_like_agent("/help /clear /model"));
        // Two of them are.
        assert!(looks_like_agent("(esc to interrupt)  ·  1.2k tokens"));
        assert!(looks_like_agent("esc to interrupt\n? for shortcuts   shift+tab to cycle"));
    }

    #[test]
    fn tokens_are_counted_before_and_after_the_word() {
        assert!(shows_usage("12.3k tokens"));
        assert!(shows_usage("↑ 800 tokens"));
        assert!(shows_usage("tokens: 3.2k sent"));
        assert!(shows_usage("98% context left"));
        assert!(!shows_usage("no tokens here"));
        assert!(!shows_usage("number of tokens (see below)"));
        assert!(!shows_usage("tokens"));
    }

    #[test]
    fn programs_that_carry_or_edit_or_build_are_never_agents() {
        for program in ["ssh", "tmux", "vim", "nvim", "less", "htop", "cargo", "npm", "python3", "python3.12", "node", "docker", "Python"] {
            assert!(never(program), "{program}");
        }
        assert!(never("SSH"));
        assert!(never("python3.12"));
        assert!(never("node18"));
        for program in ["my-agent", "claude", "crush", "zed-agent", "agent"] {
            assert!(!never(program), "{program}");
        }
    }

    #[test]
    fn only_a_name_that_can_be_typed_is_taught() {
        for program in ["my-agent", "agent_2", "tool.v2", "c++"] {
            assert!(teachable(program), "{program}");
        }
        for program in ["", "-x", "has space", "a/b", "quote\"d", &"x".repeat(65)] {
            assert!(!teachable(program), "{program:?}");
        }
    }

    #[test]
    fn a_program_has_to_look_like_an_agent_twice_in_a_row() {
        let mut sense = Sense::default();
        assert!(!sense.look(Some("zed-agent"), || CLAUDE_WORKING.to_string()));
        assert_eq!(sense.seems(), None);
        // The second look says it.
        assert!(sense.look(Some("zed-agent"), || CLAUDE_WORKING.to_string()));
        assert_eq!(sense.seems(), Some("zed-agent"));
        // Looking again changes nothing.
        assert!(!sense.look(Some("zed-agent"), || CODEX_WORKING.to_string()));
        assert_eq!(sense.seems(), Some("zed-agent"));
    }

    #[test]
    fn a_program_that_stops_looking_like_one_is_forgotten() {
        let mut sense = Sense::default();
        for _ in 0..6 {
            sense.look(Some("zed-agent"), || CLAUDE_WORKING.to_string());
        }
        assert_eq!(sense.seems(), Some("zed-agent"));
        // The votes are kept to a few, so that it does not take long.
        let mut told = false;
        for _ in 0..MOST {
            told |= sense.look(Some("zed-agent"), || "$ ".to_string());
        }
        assert!(told);
        assert_eq!(sense.seems(), None);
    }

    #[test]
    fn another_program_starts_afresh_and_none_forgets_it_all() {
        let mut sense = Sense::default();
        sense.look(Some("one"), || CLAUDE_WORKING.to_string());
        sense.look(Some("one"), || CLAUDE_WORKING.to_string());
        assert_eq!(sense.seems(), Some("one"));
        // Another program in the same pane is not what was seen.
        assert!(sense.look(Some("two"), || CLAUDE_WORKING.to_string()));
        assert_eq!(sense.seems(), None);
        sense.look(Some("two"), || CLAUDE_WORKING.to_string());
        assert_eq!(sense.seems(), Some("two"));
        // The shell is back: nothing is said, and the screen is not looked at.
        assert!(sense.look(None, || unreachable!("no one asked for the screen")));
        assert_eq!(sense, Sense::default());
        assert!(!sense.look(None, || unreachable!("no one asked for the screen")));
    }

    /// The votes of a pane whose screen printed nothing between the looks are the same as if its text had been read at every look.
    #[test]
    fn a_screen_that_has_not_changed_gives_the_vote_it_gave_and_is_not_read() {
        for (screen, word) in [(CLAUDE_WORKING, "an agent's"), ("$ ", "a shell's")] {
            let (mut read, mut kept) = (Sense::default(), Sense::default());
            for look in 0..10 {
                let told = read.look(Some("zed-agent"), || screen.to_string());
                let told_again = kept.look_as(Some("zed-agent"), look > 0, || {
                    assert_eq!(look, 0, "the text of {word} screen was made again at look {look}");
                    screen.to_string()
                });
                assert_eq!((told, read.seems()), (told_again, kept.seems()), "{word} screen at look {look}");
            }
            assert_eq!(read, kept, "{word} screen");
        }
    }

    #[test]
    fn a_program_that_was_not_looked_at_before_is_read_though_the_screen_is_said_to_be_the_same() {
        let mut sense = Sense::default();
        let mut reads = 0;
        sense.look_as(Some("one"), true, || {
            reads += 1;
            CLAUDE_WORKING.to_string()
        });
        sense.look_as(Some("two"), true, || {
            reads += 1;
            CLAUDE_WORKING.to_string()
        });
        assert_eq!(reads, 2, "there was no look to take again, and another program has not been looked at");
    }
}
