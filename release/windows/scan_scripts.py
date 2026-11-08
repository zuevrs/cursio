#!/usr/bin/env python3
"""Reads shell scripts (the drivers of the e2e suite) and says, for each, what in it a Windows PC will not do as it is.

usage: python3 release/windows/scan_scripts.py [--table | --lines] SCRIPT...      (--table is the default)

It reads text and runs nothing, and it needs no package (stdlib only). For each script it looks for the things in RULES below, each with its
reason in words, so that a person can check the table by reading the rule, and prints a Markdown table (--table) with one row for each script:

    | script | Windows | what is POSIX or Mac-only (the first line of each kind) |

`Windows` is `no` when a rule of the kind `no` matched (the thing is the app's or the system's and Windows has none of it: a program of macOS,
a signal, a pty tool, a place like /Users, a shell command typed into a pane that is PowerShell or cmd there), `edit` when only rules of the
kind `edit` matched (a line of the script has to change: a path of its own in a file of steps, a BSD option that Git Bash's GNU tool has not),
and `as is` when nothing matched.

It is a first reading and not a judge: a match is a line to look at (the table says which), and a script with no match can still need a look.
Comments are left out. `release/windows/scripts.md` says what the table is for, and why the list of the e2e scripts in it is empty.
"""
import os
import re
import sys

# Where a command may begin on a line: at its start, after ; & | ( ` or $( , or after then / do / else.
CMD = r"(?:^|[;&|(`]\s*|\$\(\s*|\b(?:then|do|else)\s+)"


def command(names):
    return CMD + r"(?:" + names + r")(?=\s|$|;|\)|\|)"


# (kind, label, pattern, reason). kind: "no" = does not exist or does not work on Windows; "edit" = a line of the script has to change.
RULES = [
    ("no", "a program of macOS (osascript, pbcopy, sips, defaults, launchctl, screencapture, hdiutil, codesign ...)",
     command(r"osascript|pbcopy|pbpaste|sips|defaults|launchctl|afplay|screencapture|caffeinate|mdfind|plutil|codesign|hdiutil|diskutil"),
     "a program of macOS: Windows has none of it"),
    ("no", "open (the Mac's launcher)", command(r"open") + r"(?=\s+(?:-[a-zA-Z]+\s+)*[\"'$/~.])", "`open` is the Mac's launcher, not a program of Windows"),
    ("no", "lsof / pgrep / pkill / killall", command(r"lsof|pgrep|pkill|killall|ps\s+-[a-zA-Z]*o"),
     "process tools of a Unix: Git Bash has `ps` but not these, and the app's processes have other names there"),
    ("no", "kill -SIGNAL / trap on a signal", r"\bkill\s+-(?!0\b)(?:[A-Z]+|[0-9]+)\b|\btrap\s+[^#]*\s(?:INT|TERM|HUP|USR1|USR2)\b",
     "a signal is not how Windows ends a program (`taskkill` does)"),
    ("no", "mkfifo / a terminal tool (expect, socat, tmux, screen, stty)", command(r"mkfifo|expect|socat|tmux|screen|stty"),
     "a fifo or a terminal tool of a Unix"),
    ("no", "chown / umask / setfacl / chgrp", command(r"chown|umask|setfacl|chgrp"),
     "file modes and owners are a Unix's: a file of Windows has none to read"),
    ("no", "ln -s (a symbolic link)", r"\bln\s+-[a-zA-Z]*s", "a link needs Developer Mode or an administrator on Windows"),
    ("no", "a place of a Mac or a Unix (/Users, /Applications, /Library, /private, /proc, /dev/pts, /etc, /usr/local, /opt, /var, /bin/zsh)",
     r"(?<![\w.])(?:/dev/(?:ptmx|tty|fd|pts)\b|/proc/|/Users/|/Applications/|/Library/|/private/|/usr/(?:local|share|libexec)/|/opt/|/var/|/etc/|/bin/(?:zsh|dash|ksh)\b)",
     "a place that Windows has not"),
    ("no", "a Unix socket by its path (.sock, nc -U, socat UNIX)", r"\.sock\b|\bnc\s+-U\b|UNIX-CONNECT|UNIX-LISTEN",
     "the socket of the session server is a file on a Mac; its Windows form is not a file that a script can name"),
    ("no", "SHELL=/bin/... given to the app", r"\bSHELL=\"?/bin/\S+",
     "the app on Windows chooses PowerShell 7, Windows PowerShell or cmd by itself (src/os_shell.rs) and does not read SHELL"),
    ("no", "a command typed into a pane that is sh's (type ls, cat, printf, grep ...)",
     r"\btype\s+(?:[^\\\s]*\s+)*?(?:ls|cat|printf|grep|sed|awk|head|tail|touch|seq|sleep|yes|export|source|bash|sh|env|test)\b",
     "a pane on Windows is PowerShell or cmd, not sh: another shell reads what the script types"),
    ("edit", "/tmp in a file of steps or an argument of the app", r"(?<![\w.$])/tmp/[\w.$/{}-]+",
     "Git Bash's /tmp is not the app's /tmp: MSYS turns a path into a Windows one in an argument or a variable, never in the text of a file"),
    ("edit", "stat -f (BSD stat)", r"\bstat\s+-f\b", "Git Bash has GNU stat, whose option is -c"),
    ("edit", "sed -i '' / sed -i.bak (BSD sed)", r"\bsed\s+-i\s*(?:''|\"\"|\.[a-z]+)", "GNU sed in Git Bash takes -i with no argument"),
    ("edit", "date -j / -r / -v (BSD date)", r"\bdate\s+-[a-zA-Z]*[jrv]\b", "BSD options: Git Bash has GNU date"),
    ("edit", "md5 / shasum -a / gsed / gdate (BSD and Homebrew names)", command(r"md5|shasum\s+-a|gstat|gsed|gdate|ggrep|greadlink"),
     "Git Bash has md5sum, sha256sum and the GNU tools under their own names"),
    ("edit", "readlink -f / realpath", r"\breadlink\s+-f\b|\brealpath\b", "gives a POSIX path that the app does not read: use `cygpath -m`"),
    ("edit", "python3 / node / jq / nc / curl on the PATH", command(r"python3|node|jq|nc|curl"),
     "a tool that the PC may not have on the PATH that rr.sh gives (Git's /usr/bin and Windows' own folders)"),
    ("edit", "an agent by its name (claude, codex, omp, opencode, cursor-agent, gemini, grok)", command(r"claude|codex|omp|opencode|cursor-agent|gemini|grok"),
     "a real agent must never start in a script: rr.sh puts stand-ins first on the PATH"),
]
COMPILED = [(kind, label, re.compile(pattern), reason) for kind, label, pattern, reason in RULES]


def without_comment(line):
    """The line with a trailing comment taken off: a # that begins a word and is outside quotes."""
    quote = ""
    for at, char in enumerate(line):
        if quote:
            if char == quote:
                quote = ""
        elif char in "'\"":
            quote = char
        elif char == "#" and (at == 0 or line[at - 1] in " \t;"):
            return line[:at]
    return line


def read(path):
    with open(path, encoding="utf-8", errors="replace") as handle:
        return handle.read().replace("\r\n", "\n").split("\n")


def scan(path):
    """[kind, label, first line number, its text, how many lines, reason] for each rule that matched, in the order of RULES."""
    found = {}
    for number, raw in enumerate(read(path), 1):
        code = without_comment(raw)
        text = code.strip()
        if not text:
            continue
        for kind, label, regex, reason in COMPILED:
            if regex.search(code):
                if label in found:
                    found[label][4] += 1
                else:
                    found[label] = [kind, label, number, text[:90], 1, reason]
    return [found[label] for _, label, _, _ in COMPILED if label in found]


def verdict(matches):
    if any(match[0] == "no" for match in matches):
        return "no"
    return "edit" if matches else "as is"


def cell(text):
    return text.replace("|", "\\|")


def table(paths):
    rows = ["| script | Windows | what is POSIX or Mac-only (the first line of each kind) |", "| --- | --- | --- |"]
    for path in paths:
        matches = scan(path)
        what = "<br>".join(
            f"{cell(m[1])}: line {m[2]} `{cell(m[3].replace('`', ''))}`{f' (+{m[4] - 1} more)' if m[4] > 1 else ''}, {m[5]}" for m in matches
        )
        rows.append(f"| `{os.path.basename(path)}` | {verdict(matches)} | {what or 'nothing found'} |")
    return "\n".join(rows)


def lines(paths):
    return "\n".join(f"{path}:{m[2]}: [{m[0]}] {m[1]} ({m[4]}x): {m[3]}" for path in paths for m in scan(path))


def main(argv):
    mode, paths = "table", []
    for arg in argv:
        if arg in ("--table", "--lines"):
            mode = arg[2:]
        elif arg in ("-h", "--help"):
            print(__doc__)
            return 0
        else:
            paths.append(arg)
    if not paths:
        print("usage: scan_scripts.py [--table | --lines] SCRIPT...", file=sys.stderr)
        return 2
    missing = [path for path in paths if not os.path.isfile(path)]
    if missing:
        print("no such file: " + ", ".join(missing), file=sys.stderr)
        return 2
    print(table(paths) if mode == "table" else lines(paths))
    return 0


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    sys.exit(main(sys.argv[1:]))
