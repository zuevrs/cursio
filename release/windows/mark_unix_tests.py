#!/usr/bin/env python3
"""mark_unix_tests.py: put `#[cfg(unix)]` on the tests that need a Unix, so that `cargo test` compiles and runs on Windows.

    python3 release/windows/mark_unix_tests.py                    say what would be marked (a dry run: nothing is written)
    python3 release/windows/mark_unix_tests.py --do               write the marks
    python3 release/windows/mark_unix_tests.py --check            a dry run that exits 1 when something is left to mark (for a gate)
    python3 release/windows/mark_unix_tests.py --errors LOG --do  mark what the compiler of Windows refused (see below)
    python3 release/windows/mark_unix_tests.py --names FILE --do  mark the tests that a run of the tests named (see below)

What it does. It reads every file of `src/` that a `mod` reaches from `src/main.rs`, finds the functions marked `#[test]` or
`#[gpui_kit::test]` in test code, and puts ONE line, `#[cfg(unix)]`, above the attribute of each test that needs a Unix: its body, or a helper
of test code that it calls, has `std::os::unix` or `std::os::fd` (or a name that the file brings in from them: `symlink`, `PermissionsExt`),
`libc::`, a symbolic link, a signal, a process group, a pty, a shell script (`#!/bin/sh`), `sh -c`, a file mode (`0o600`, `set_mode`), the
path of a Unix program where something runs it (`Command::new("/bin/sh")`) or a Unix program by its bare name (`Command::new("cat")`), or
`/proc`, `/dev/tty`. A socket is not one by itself: `UnixStream` that is `os_socket::Stream` is a socket that Windows has too; a test that
names `std::os::unix::net` is. It never changes a body and never takes a line away, so a conflict with another pack's edit is that one
line, and a second run marks nothing twice (a test that is already gated is left alone).

What it also gates, because the tests need it to compile: a helper function of test code that has a name that only a Unix has (`libc::`,
`std::os::unix` and the like), the `use` lines that import one, and the callers of such a helper. A helper that only writes a stand-in
shell script is not gated: the tests that call it are, so that Windows still compiles it. A call is read as the compiler reads it: a function
of the same module, one that the module imports by name or with a glob (`use super::*`), `module::name(`, `Type::name(`, and `.name(` for the
methods of the same file or the only method of that name in the crate; a name that two functions share is never guessed. A helper that has a
twin for Windows (`#[cfg(unix)] fn a` and `#[cfg(not(unix))] fn a`) asks for nothing, and a file mode or `sh -c` in a helper (a fixture
that most callers do not depend on: the run of build175 on the PC says 2 of 28 and 3 of 19 did) does not mark its callers: in a test's own
body it does. macOS and Linux are never touched: `cfg(unix)` is true there.

It is a first sweep, not a judge: it knows what a body NAMES and not what a test DOES. A test it marks may run on Windows all the same (a
laptop with Git for Windows has `sh`), and a test it does not mark may still need a Unix (a stand-in script that comes through a macro, a
`Drop` that kills a process group). The run on the PC settles it, and `--names` is how that is written down.

What it leaves alone: a test whose body already has a Windows branch (`cfg!(...)`, `#[cfg(...)]`, `os::windows`), a test that is already gated
for Unix (`unix`, `not(windows)`, `target_os = "macos"` and the like, on the test or on a module around it or on the `mod x;` line that
declares its file), a test that is already ignored on Windows (`cfg_attr(windows, ignore = ...)`), and everything outside test code.

--errors LOG   LOG is what `cargo check --tests` or `release/windows/check.sh tests` wrote (the short form `file:line:col: error`, or the long
               form with `-->` lines). Each error that lies in test code gets the one line above the smallest item that holds it: a test, a
               helper, a `use`, a `const`. Run it, check again, run it again until the count is 0: each round takes away what the last one
               uncovered (a caller of a helper that is gone). An error in code that is not test code is told and never marked: that is a
               port, and `docs/WINDOWS.md` says how.
--names FILE   FILE has one test per line as the harness prints it (`module::sub::name`), and after a tab, optionally, a reason in words. With
               no reason the test gets `#[cfg(unix)]` (it needs a Unix); with one it gets
               `#[cfg_attr(windows, ignore = "REASON")]` (it could run on Windows and does not yet: the number of those is a number that only
               goes down, `.github/windows-errors.txt`).

Standard library only; Python 3.8 or later. Every run says what it marked, one line for each: `file:line  test  [why]`.
"""

import argparse
import os
import re
import sys

# ---------------------------------------------------------------------------------------------------------------------------------
# Reading Rust: just enough of the lexer and of the item structure to find a function, its attributes and its end.

TOKEN = re.compile(r'//|/\*|"|\'|(?<![A-Za-z0-9_])(?:br|cr|r)#*"')
NON_NEWLINE = re.compile(r"[^\r\n]")
BRACE = re.compile(r"[{}]")
HEADER_STOP = re.compile(r"[()\[\]{};]")


def blanked(src, spans):
    """`src` with the text of every span replaced by spaces (line breaks stay, so every offset and every line number is the same)."""
    out, last = [], 0
    for start, end in sorted(spans):
        out.append(src[last:start])
        out.append(NON_NEWLINE.sub(" ", src[start:end]))
        last = end
    out.append(src[last:])
    return "".join(out)


def mask(src):
    """(code, text): `code` has the comments and the insides of the strings and characters blanked, `text` only the comments."""
    n = len(src)
    comments, strings = [], []
    i = 0
    while True:
        m = TOKEN.search(src, i)
        if not m:
            break
        token, a = m.group(0), m.start()
        if token == "//":
            j = src.find("\n", a)
            j = n if j < 0 else j
            comments.append((a, j))
            i = j
        elif token == "/*":
            depth, j = 1, a + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            comments.append((a, j))
            i = j
        elif token == '"':
            j = a + 1
            while True:
                q = src.find('"', j)
                if q < 0:
                    j = n
                    break
                k, slashes = q - 1, 0
                while k > a and src[k] == "\\":
                    slashes, k = slashes + 1, k - 1
                j = q + 1
                if slashes % 2 == 0:
                    break
            strings.append((a, j))
            i = j
        elif token == "'":
            if src.startswith("\\", a + 1):
                j = a + 2
                if src[j : j + 2] == "u{":
                    close = src.find("}", j)
                    j = close + 1 if close >= 0 else j + 1
                elif src[j : j + 1] == "x":
                    j += 3
                else:
                    j += 1
                if src[j : j + 1] == "'":
                    strings.append((a, j + 1))
                    i = j + 1
                else:
                    i = a + 1
            elif a + 2 < n and src[a + 2] == "'" and src[a + 1] != "'":
                strings.append((a, a + 3))
                i = a + 3
            else:
                i = a + 1  # a lifetime or a loop label
        else:  # a raw string: r"..." r#"..."# br#"..."# cr"..."
            hashes = token[token.index("r") + 1 : -1]
            close = '"' + hashes
            q = src.find(close, m.end())
            j = n if q < 0 else q + len(close)
            strings.append((a, j))
            i = j
    return blanked(src, comments + strings), blanked(src, comments)


def brace_map(code):
    """The offset of the `}` that closes each `{`."""
    stack, closes = [], {}
    for m in BRACE.finditer(code):
        if m.group() == "{":
            stack.append(m.start())
        elif stack:
            closes[stack.pop()] = m.start()
    return closes


# The `cfg` language, only what the question "does this stand for a Unix?" needs.

def parse_cfg(s):
    """`all(unix, not(windows))` as nested tuples: ("atom", n), ("kv", k, v), ("all", [..]), ("any", [..]), ("not", x)."""
    tokens = re.findall(r'[A-Za-z_][A-Za-z0-9_]*|"[^"]*"|[(),=]', s)
    pos = [0]

    def peek():
        return tokens[pos[0]] if pos[0] < len(tokens) else None

    def take():
        pos[0] += 1
        return tokens[pos[0] - 1]

    def expr():
        name = take()
        if peek() == "(":
            take()
            args = []
            while peek() not in (")", None):
                args.append(expr())
                if peek() == ",":
                    take()
            if peek() == ")":
                take()
            return (name, args) if name in ("all", "any") else ("not", args[0]) if name == "not" and args else ("atom", name)
        if peek() == "=":
            take()
            return ("kv", name, take().strip('"'))
        return ("atom", name)

    return expr() if tokens else ("atom", "")


NOT_WINDOWS_OS = {"macos", "linux", "ios", "android", "freebsd", "netbsd", "openbsd", "dragonfly", "solaris", "illumos"}


def unix_only(p):
    """True when the predicate cannot hold on Windows."""
    kind = p[0]
    if kind == "atom":
        return p[1] == "unix"
    if kind == "kv":
        return (p[1] == "target_family" and p[2] == "unix") or (p[1] == "target_os" and p[2] in NOT_WINDOWS_OS)
    if kind == "not":
        return windows_only(p[1])
    if kind == "all":
        return any(unix_only(x) for x in p[1])
    if kind == "any":
        return bool(p[1]) and all(unix_only(x) for x in p[1])
    return False


def windows_only(p):
    kind = p[0]
    if kind == "atom":
        return p[1] == "windows"
    if kind == "kv":
        return (p[1] == "target_family" and p[2] == "windows") or (p[1] == "target_os" and p[2] == "windows")
    if kind == "not":
        return unix_only(p[1])
    if kind == "all":
        return any(windows_only(x) for x in p[1])
    if kind == "any":
        return bool(p[1]) and all(windows_only(x) for x in p[1])
    return False


def is_test_cfg(p):
    kind = p[0]
    if kind == "atom":
        return p[1] == "test"
    if kind == "all":
        return any(is_test_cfg(x) for x in p[1])
    if kind == "any":
        return bool(p[1]) and all(is_test_cfg(x) for x in p[1])
    return False


CFG_ATTR = re.compile(r"^#!?\[\s*cfg\s*\((.*)\)\s*\]$", re.S)
CFG_ATTR_IGNORE = re.compile(r"^#!?\[\s*cfg_attr\s*\(\s*(.*?)\s*,\s*ignore\b", re.S)
TEST_ATTR = re.compile(r"^#\[\s*(?:\w+::)*test(?:_case)?\s*(?:\(.*\))?\s*\]$", re.S)


def attr_says_unix_only(attrs):
    for a in attrs:
        m = CFG_ATTR.match(a)
        if m and unix_only(parse_cfg(m.group(1))):
            return True
    return False


def attr_says_test(attrs):
    for a in attrs:
        m = CFG_ATTR.match(a)
        if m and is_test_cfg(parse_cfg(m.group(1))):
            return True
    return False


def attr_says_ignored_on_windows(attrs):
    for a in attrs:
        m = CFG_ATTR_IGNORE.match(a)
        if m and windows_only(parse_cfg(m.group(1))):
            return True
    return False


class Item:
    """One item of Rust: a function, a `use`, a `mod`, an `impl` ... with the attributes above it and the offsets of where it stands."""

    def __init__(self, kind, name, attrs, attr_start, test_attr_start, start, end, body):
        self.kind, self.name, self.attrs = kind, name, attrs
        self.attr_start, self.test_attr_start = attr_start, test_attr_start
        self.start, self.end, self.body = start, end, body
        self.children = []
        self.parent = None
        self.gated = False  # a Unix-only gate on it or on something around it
        self.test_code = False  # inside test code
        self.modpath = ()  # the path of the module it is in, as the harness prints it
        self.is_test = False  # a function with a test attribute


FN_HEAD = re.compile(r"(?:(?:default|const|async|unsafe|safe|extern(?: \"[^\"]*\")?)\s+)*fn\s+([A-Za-z_]\w*)")
VIS = re.compile(r"^pub(?:\s*\([^)]*\))?\s+")


def impl_type(header):
    """The type an `impl` header is for: `impl<T> Trait for Foo<T> where ...` gives `Foo`."""
    h = " ".join(header.split())
    h = re.sub(r"^(?:unsafe\s+)?impl\b", "", h).strip()
    if h.startswith("<"):
        depth = 0
        for k, ch in enumerate(h):
            if ch == "<":
                depth += 1
            elif ch == ">" and h[k - 1 : k] != "-":
                depth -= 1
                if depth == 0:
                    h = h[k + 1 :].strip()
                    break
    h = h.split(" where ")[0]
    if " for " in h:
        h = h.split(" for ", 1)[1]
    h = re.sub(r"^(?:[&*]\s*)*(?:mut\s+|const\s+|dyn\s+)?", "", h.strip())
    m = re.match(r"(?:[A-Za-z_]\w*::)*([A-Za-z_]\w*)", h)
    return m.group(1) if m else ""


def is_trait_impl(header):
    """`impl Trait for Type` (a method of it cannot be taken away alone: the trait wants it), not `impl Type`."""
    h = re.sub(r"^(?:unsafe\s+)?impl\b", "", " ".join(header.split())).strip()
    previous = None
    while previous != h:
        previous, h = h, re.sub(r"<[^<>]*>", "", h)
    return bool(re.search(r"\bfor\b", h.split(" where ")[0]))


def classify(header):
    h = VIS.sub("", " ".join(header.split()))
    m = FN_HEAD.match(h)
    if m:
        return "fn", m.group(1)
    if re.match(r"(?:unsafe\s+)?impl\b", h):
        return "impl", impl_type(h)
    for kind, pat in (
        ("use", r"use\b"),
        ("mod", r"mod\s+([A-Za-z_]\w*)"),
        ("trait", r"(?:unsafe\s+)?trait\s+([A-Za-z_]\w*)"),
        ("struct", r"struct\s+([A-Za-z_]\w*)"),
        ("enum", r"enum\s+([A-Za-z_]\w*)"),
        ("union", r"union\s+([A-Za-z_]\w*)"),
        ("static", r"static\s+(?:mut\s+)?([A-Za-z_]\w*)"),
        ("const", r"const\s+([A-Za-z_]\w*)"),
        ("type", r"type\s+([A-Za-z_]\w*)"),
        ("macro", r"macro_rules\s*!"),
    ):
        m = re.match(pat, h)
        if m:
            return kind, (m.group(1) if m.groups() else "")
    return "other", ""


def parse_items(code, text, closes, lo, hi, parent=None):
    """The items that stand directly between offsets lo and hi (the inside of a file, a `mod`, an `impl` or a `trait`)."""
    items = []
    i = lo
    while i < hi:
        while i < hi and code[i].isspace():
            i += 1
        if i >= hi:
            break
        attrs, attr_start, test_attr_start = [], i, None
        while code.startswith("#", i) and i + 1 < hi and code[i + 1] in "[!":
            j = i + 1
            if code[j] == "!":
                j += 1
            if j >= hi or code[j] != "[":
                break
            depth, k = 0, j
            while k < hi:
                if code[k] == "[":
                    depth += 1
                elif code[k] == "]":
                    depth -= 1
                    if depth == 0:
                        break
                k += 1
            attr = text[i : k + 1]
            if TEST_ATTR.match(attr) and test_attr_start is None:
                test_attr_start = i
            attrs.append(attr)
            i = k + 1
            while i < hi and code[i].isspace():
                i += 1
        if i >= hi:
            break
        if code[i] == ";":
            i += 1
            continue
        start, depth, stop, ch = i, 0, None, None
        for m in HEADER_STOP.finditer(code, start, hi):
            c = m.group()
            if c in "([":
                depth += 1
            elif c in ")]":
                depth -= 1
            elif depth <= 0:
                stop, ch = m.start(), c
                break
        if stop is None:
            break
        kind, name = classify(code[start:stop])
        if ch == "{":
            close = closes.get(stop)
            if close is None:
                break
            item = Item(kind, name, attrs, attr_start, test_attr_start, start, close + 1, (stop, close))
            if kind in ("mod", "impl", "trait"):
                item.children = parse_items(code, text, closes, stop + 1, close, item)
            i = close + 1
        else:  # a `;`
            kind = "mod_decl" if kind == "mod" else kind
            item = Item(kind, name, attrs, attr_start, test_attr_start, start, stop + 1, None)
            i = stop + 1
        item.parent = parent
        item.trait_impl = kind == "impl" and is_trait_impl(code[start:stop])
        item.is_test = kind == "fn" and test_attr_start is not None
        items.append(item)
    return items


# ---------------------------------------------------------------------------------------------------------------------------------
# The files of the crate and which of them are test code.

class SourceFile:
    def __init__(self, path, rel, gated, test, modpath):
        self.path, self.rel, self.gated, self.test, self.modpath = path, rel, gated, test, modpath
        with open(path, "rb") as handle:
            raw = handle.read()
        self.src = raw.decode("utf-8", errors="surrogateescape")
        self.eol = "\r\n" if b"\r\n" in raw else "\n"
        self.code, self.text = mask(self.src)
        self.closes = brace_map(self.code)
        self.items = parse_items(self.code, self.text, self.closes, 0, len(self.src))
        self.line_starts = None

    def line_of(self, offset):
        if self.line_starts is None:
            self.line_starts = [0] + [m.end() for m in re.finditer(r"\n", self.src)]
        lo, hi = 0, len(self.line_starts)
        while lo < hi:
            mid = (lo + hi) // 2
            if self.line_starts[mid] <= offset:
                lo = mid + 1
            else:
                hi = mid
        return lo  # 1-based

    def walk(self, items=None):
        for item in self.items if items is None else items:
            yield item
            if item.children:
                yield from self.walk(item.children)

    def unix_imports(self):
        """(names, traits): what this file brings in from `std::os::unix` and `std::os::fd`, and which of those are extension traits.

        A name that the file also has from somewhere else (a `Stream` that is `UnixStream` here and a struct of its own there, or an
        import from `os_socket`) is no Unix name: it means something on Windows too."""
        if getattr(self, "_unix_imports", None) is None:
            names, other = set(), set()
            for item in self.walk():
                if item.kind == "use":
                    text = self.code[item.start : item.end]
                    words = {w for w in re.findall(r"[A-Za-z_]\w*", text) if w not in USE_WORDS and w != "_"}
                    (names if UNIX_USE.search(text) else other).update(words)
                elif item.kind in ("fn", "struct", "enum", "union", "type", "const", "static", "mod", "trait") and not item.gated and item.name:
                    other.add(item.name)
            names -= other
            self._unix_imports = (names, {n for n in names if n in UNIX_TRAIT_METHODS})
        return self._unix_imports


def module_dir(path):
    base = os.path.basename(path)
    if base in ("mod.rs", "main.rs", "lib.rs"):
        return os.path.dirname(path)
    return os.path.join(os.path.dirname(path), base[:-3])


def read_crate(root):
    """Every file of src/ that a `mod` reaches from main.rs, with the flags it inherits: [SourceFile]."""
    src = os.path.join(root, "src")
    main = os.path.join(src, "main.rs")
    files, seen = [], set()

    def visit(path, gated, test, modpath):
        real = os.path.normcase(os.path.abspath(path))
        if real in seen or not os.path.isfile(path):
            return
        seen.add(real)
        rel = os.path.relpath(path, root).replace("\\", "/")
        sf = SourceFile(path, rel, gated, test, modpath)
        files.append(sf)
        flag(sf.items, gated, test, modpath, sf, module_dir(path))

    def flag(items, gated, test, modpath, sf, folder):
        for item in items:
            item.gated = gated or attr_says_unix_only(item.attrs)
            item.test_code = test or attr_says_test(item.attrs)
            item.modpath = modpath
            if item.kind == "mod":
                inner = modpath + (item.name,)
                flag(item.children, item.gated, item.test_code, inner, sf, os.path.join(folder, item.name))
            elif item.kind in ("impl", "trait"):
                flag(item.children, item.gated, item.test_code, modpath, sf, folder)
            elif item.kind == "mod_decl":
                target = None
                for a in item.attrs:
                    m = re.match(r'^#\[\s*path\s*=\s*"([^"]*)"\s*\]$', a)
                    if m:
                        target = os.path.join(os.path.dirname(sf.path) if folder == module_dir(sf.path) else folder, m.group(1))
                if target is None:
                    for cand in (os.path.join(folder, item.name + ".rs"), os.path.join(folder, item.name, "mod.rs")):
                        if os.path.isfile(cand):
                            target = cand
                            break
                if target:
                    visit(target, item.gated, item.test_code, modpath + (item.name,))

    visit(main, False, False, ())
    return files


# ---------------------------------------------------------------------------------------------------------------------------------
# What needs a Unix.

# What the `libc` crate has for Windows too (its `src/windows/mod.rs`, version 0.2.190): `libc::getpid()` and `libc::atexit(..)` compile
# there and are no ask of a Unix. The errno numbers are among them: they compile, and what they mean is the runtime marker below.
LIBC_ON_WINDOWS = (
    "c_[a-z_0-9]+|size_t|ssize_t|off_t|time_t|timespec|timeval|tm|intptr_t|uintptr_t|"
    "EACCES|EAGAIN|ECONNREFUSED|ECONNRESET|EEXIST|EFBIG|EINTR|EINVAL|EIO|EISDIR|ELOOP|EMFILE|ENAMETOOLONG|ENFILE|ENOENT|ENOEXEC|ENOMEM|"
    "ENOSPC|ENOSYS|ENOTDIR|ENOTSUP|EOPNOTSUPP|EPERM|EPIPE|EROFS|ESRCH|ETIMEDOUT|ETXTBSY|EWOULDBLOCK|EXDEV|"
    "O_CREAT|O_EXCL|O_RDONLY|O_RDWR|O_WRONLY|O_APPEND|O_TRUNC|SIGABRT|SIGINT|SIGSEGV|SIGTERM|SIG_DFL|SIG_IGN|sighandler_t|"
    "STDIN_FILENO|STDOUT_FILENO|STDERR_FILENO|"
    "_exit|abort|access|atexit|chdir|close|dup|dup2|exit|getpid|getsockopt|setsockopt|isatty|localtime_s|pipe|raise|read|signal|time|write"
)

# Names that only a Unix has: a body that holds one does not compile on Windows (or means something else there).
COMPILE = [
    ("std::os::unix", re.compile(r"\bos::unix\b")),
    ("std::os::fd", re.compile(r"\bos::fd\b")),
    ("libc", re.compile(r"\blibc\s*::\s*(?!(?:%s)\b)[A-Za-z_]" % LIBC_ON_WINDOWS)),
]

# A name that a file brings in from `std::os::unix` (`UnixStream`, `symlink`, `PermissionsExt` ...) is a Unix thing wherever it is used in
# that file. (`UnixStream` alone is not: `use crate::os_socket::Stream as UnixStream` is a socket that Windows has too.) The methods
# of an extension trait are not named after it: a body that calls one of them, in a file that brought the trait in, is a Unix body.
UNIX_USE = re.compile(r"\bos::(?:unix|fd)\b")
USE_WORDS = {"use", "pub", "crate", "self", "super", "std", "core", "os", "unix", "fd", "fs", "net", "ffi", "process", "io", "thread", "raw", "prelude", "as", "in"}
UNIX_TRAIT_METHODS = {
    "PermissionsExt": r"\.(?:mode|set_mode)\s*\(|\bfrom_mode\s*\(",
    "MetadataExt": r"\.(?:mode|ino|dev|nlink|uid|gid|rdev|blksize|blocks)\s*\(\s*\)",
    "OpenOptionsExt": r"\.(?:mode|custom_flags)\s*\(",
    "CommandExt": r"\.(?:pre_exec|exec|uid|gid|groups|process_group|arg0)\s*\(",
    "ExitStatusExt": r"\.(?:signal|core_dumped|stopped_signal|into_raw)\s*\(",
    "FileExt": r"\.(?:read_at|write_at|read_exact_at|write_all_at)\s*\(",
    "AsRawFd": r"\.as_raw_fd\s*\(",
    "FromRawFd": r"\bfrom_raw_fd\s*\(",
    "IntoRawFd": r"\.into_raw_fd\s*\(",
    "AsFd": r"\.as_fd\s*\(",
}

# A helper that has one of these does not ask its callers for a Unix: a fixture that makes a file with a mode, or that names `sh -c` in
# the data of a config, is a fixture that most of its callers do not depend on (the run of build175 on the PC: 2 of 28 did, and 3 of 19).
# The test that has one of them in its own body is marked all the same.
WEAK = {"a file mode", "sh -c"}

# What compiles on Windows and does not work there (looked for in the code, with the strings blanked).
RUNTIME_CODE = [
    ("a file mode", re.compile(r"\b(?:set_mode|from_mode|mode_of)\s*\(|\b0o[0-7]{3,4}\b")),
    ("a Unix errno number", re.compile(r"\blibc\s*::\s*E[A-Z0-9]{3,}\b")),
    ("a symbolic link", re.compile(r"\bsymlink(?:_file|_dir)?\s*\(")),
    ("a signal", re.compile(r"\bSIG(?:TERM|KILL|INT|HUP|QUIT|STOP|CONT|CHLD|PIPE|USR1|USR2|ALRM)\b")),
    ("a process group", re.compile(r"\b(?:killpg|setsid|setpgid|getpgid|waitpid|process_group|pre_exec)\b")),
    ("a pty", re.compile(r"\b(?:openpty|forkpty|posix_openpt|grantpt|unlockpt|ptsname)\b")),
]

# ... and in the text, with the strings kept: a shell script and the Unix programs that the stand-ins of a test run.
UNIX_TOOLS = (
    "cat|sleep|echo|printf|touch|kill|ls|chmod|ln|true|false|env|id|uname|ps|pgrep|pkill|mkfifo|head|tail|wc|sort|grep|sed|awk|cp|mv|rm|tee|tr|"
    "yes|seq|dirname|basename|readlink|realpath|stat|nohup|setsid|timeout|stty|tput|tmux|which|sh|bash|zsh|dash"
)
RUNTIME_TEXT = [
    ("a shell script", re.compile(r"#!\s*/(?:usr/)?bin/")),
    ("sh -c", re.compile(r"\b(?:sh|bash|zsh|dash)\s+-c\b|\"(?:/bin/)?(?:sh|bash|zsh|dash)\"[^;{}]{0,60}\"-c\"")),
    ("a Unix program by its path", re.compile(r'"/(?:usr/(?:local/)?)?s?bin/(?:%s)"' % UNIX_TOOLS)),
    # (`/dev/null` is not one: Git for Windows reads it as the empty file, and a test names it to Git as `GIT_CONFIG_GLOBAL`.)
    ("a Unix device or folder", re.compile(r'"/(?:dev/(?:zero|urandom|random|tty|ptmx|pts)|proc|sys)\b')),
    ("a Unix program by its name", re.compile(r'Command::new\(\s*"(?:%s)"' % UNIX_TOOLS)),
]

# Where something is run.
RUNS = re.compile(r"\b(?:Command|Spawner|Stdio)\b|\.(?:spawn|output|status|exec)\s*\(|\b(?:spawn\w*|run_command|start_agent|start_in)\s*\(")

# A body that has a Windows branch of its own is a body that someone already ported: it is not touched.
PORTABLE = re.compile(r"\bcfg!\s*\(|#\[\s*cfg(?:_attr)?\b|\bos::windows\b|#!\[\s*cfg\b")

# A call, as it stands in the code: `name(`, `Qual::name(` or `.name(` (also with a turbofish).
CALL = re.compile(r"(?P<dot>\.\s*)?(?:(?P<qual>[A-Za-z_]\w*)\s*::\s*)?(?P<name>[A-Za-z_]\w*)\s*(?:::\s*<[^()]*>\s*)?\(")
# Names that stand for many things at once: a helper of one of them is never found from another file.
COMMON = {
    "new", "run", "start", "build", "default", "from", "with", "get", "set", "len", "is_empty", "main", "drop", "make", "open", "write",
    "read", "spawn", "init", "setup", "path", "name", "stop", "close", "send", "check", "parse", "load", "save", "list", "find", "call",
}
# Method names of the standard library that a test-side `impl` may also have: a `.name(` of them says nothing about that `impl`.
STD_METHODS = {
    "map", "expect", "unwrap", "lock", "get", "insert", "push", "pop", "len", "iter", "clone", "new", "open", "read", "write", "send", "recv",
    "join", "split", "trim", "contains", "starts_with", "ends_with", "find", "take", "next", "collect", "filter", "any", "all", "and_then",
    "ok", "err", "is_ok", "is_err", "is_some", "is_none", "remove", "clear", "extend", "borrow", "borrow_mut", "as_str", "to_string", "into",
    "from", "default", "drop", "flush", "close", "wait", "kill", "spawn", "run", "start", "stop", "is_empty", "unwrap_or", "ok_or",
    "set", "get_mut", "entry", "keys", "values", "first", "last", "min", "max", "sort", "dedup", "retain", "drain", "copied", "cloned",
}


class Def:
    """A function of test code, with what it needs and what it calls."""

    def __init__(self, sf, item):
        self.file, self.item = sf, item
        body_code = sf.code[item.start : item.end]
        body_text = sf.text[item.start : item.end]
        self.portable = bool(PORTABLE.search(body_code))
        self.compile, self.runtime = [], []
        self.hits = {}  # the first text that each marker found, for `--explain`
        if not self.portable:
            self.compile = self.scan(COMPILE, body_code)
            names, traits = sf.unix_imports()
            for name in sorted(names - set(traits)):
                if re.search(r"\b%s\b" % re.escape(name), body_code):
                    self.compile.append("std::os::unix " + name)
                    self.hits.setdefault("std::os::unix " + name, name)
                    break
            for name in sorted(traits):
                m = re.search(UNIX_TRAIT_METHODS[name], body_code)
                if m:
                    self.compile.append("std::os::unix " + name)
                    self.hits.setdefault("std::os::unix " + name, " ".join(m.group().split())[:70])
                    break
            self.runtime = self.scan(RUNTIME_CODE, body_code) + self.scan(RUNTIME_TEXT, body_text)
            # The path of a Unix program is a thing to run only where something runs: `program_name("/bin/zsh")` is a string.
            if "a Unix program by its path" in self.runtime and not RUNS.search(body_code):
                self.runtime.remove("a Unix program by its path")
        self.is_method = item.parent is not None and item.parent.kind in ("impl", "trait")
        self.owner = item.parent.name if self.is_method else ""
        self.in_trait_impl = self.is_method and item.parent.kind == "impl" and item.parent.trait_impl
        self.calls = set()  # (how, qualifier, name): how is "free" (name(), "path" (Q::name()) or "method" (.name())
        for m in CALL.finditer(body_code):
            how = "method" if m.group("dot") else ("path" if m.group("qual") else "free")
            if m.group("name") != item.name:
                self.calls.add((how, m.group("qual") or "", m.group("name")))
        self.via_compile, self.via_runtime = None, None  # the name of the helper that made it need a Unix
        self.via_def = None  # ... and the helper itself

    def cause(self, depth=0):
        """The first thing that makes this function, or the helper it calls, need a Unix."""
        if self.compile:
            return self.compile[0]
        if self.runtime:
            return self.runtime[0]
        if self.via_def is not None and depth < 30:
            return self.via_def.cause(depth + 1)
        return "a gate"

    def scan(self, markers, text):
        found = []
        for name, rx in markers:
            m = rx.search(text)
            if m:
                found.append(name)
                self.hits.setdefault(name, " ".join(m.group().split())[:70])
        return found

    def needs_compile(self):
        return bool(self.compile) or self.via_compile is not None

    def needs_runtime(self):
        return self.needs_compile() or bool(self.runtime) or self.via_runtime is not None

    def carries(self):
        """Whether a function that calls this one needs a Unix because of it (a WEAK reason does not travel)."""
        return self.needs_compile() or any(r not in WEAK for r in self.runtime) or self.via_runtime is not None

    def why(self):
        parts = list(self.compile) + [x for x in self.runtime if x not in self.compile]
        if self.via_def is not None and (not parts or (self.via_compile is not None and not self.compile)):
            parts.append(f"calls {self.via_def.item.name}: {self.via_def.cause()}")
        return ", ".join(parts)


class Mark:
    def __init__(self, sf, item, line_offset, why, attribute):
        self.file, self.item, self.offset, self.why, self.attribute = sf, item, line_offset, why, attribute

    def where(self):
        return f"{self.file.rel}:{self.file.line_of(self.offset)}"


def already_handled(item):
    return item.gated or attr_says_ignored_on_windows(item.attrs)


USE_TOKEN = re.compile(r"[A-Za-z_]\w*|::|[{},*;]")


def use_entries(code):
    """What a `use` brings in: [(segments, name)] where name is the alias, or `*` for a glob (then segments is the module)."""
    toks = USE_TOKEN.findall(code)
    while toks and toks[0] in ("pub", "use"):
        toks.pop(0)
    out = []

    def tree(i, prefix):
        path = list(prefix)
        while i < len(toks):
            t = toks[i]
            if t == "::":
                i += 1
            elif t == "{":
                i += 1
                while i < len(toks) and toks[i] != "}":
                    i = tree(i, path)
                    if i < len(toks) and toks[i] == ",":
                        i += 1
                return i + 1
            elif t == "*":
                out.append((tuple(path), "*"))
                return i + 1
            elif t in (",", "}", ";"):
                break
            elif t == "as":
                alias = toks[i + 1] if i + 1 < len(toks) else path[-1]
                if len(path) > len(prefix):
                    out.append((tuple(path), alias))
                return i + 2
            else:
                path.append(t)
                i += 1
        if len(path) > len(prefix):
            out.append((tuple(path), path[-1]))
        return i

    tree(0, [])
    return out


def static_marks(files, only=(), with_defs=False, notes=None):
    """The marks that the markers and the calls ask for (what it can only tell is added to `notes`)."""
    defs, by_name = [], {}
    others = []  # use, const, static, struct, enum, type, union in test code
    every_name = {}  # how many functions of the whole crate (test code or not) have a name
    every_method = {}  # ... and how many methods of an `impl`
    known_modules = {()}
    uses = []  # (file, item) of the `use`s in test code
    for sf in files:
        for item in sf.walk():
            if item.kind == "fn":
                if item.parent is not None and item.parent.kind in ("impl", "trait"):
                    every_method[item.name] = every_method.get(item.name, 0) + 1
                else:
                    every_name[item.name] = every_name.get(item.name, 0) + 1
            elif item.kind in ("mod", "mod_decl"):
                known_modules.add(item.modpath + (item.name,))
            if not item.test_code:
                continue
            if item.kind == "fn":
                d = Def(sf, item)
                defs.append(d)
                by_name.setdefault(item.name, []).append(d)
            elif item.kind in ("use", "const", "static", "struct", "enum", "union", "type"):
                others.append((sf, item))
                if item.kind == "use":
                    uses.append((sf, item))
    # A helper that is already gated asks its callers to be gated too; a helper with a marker asks them as well.
    for d in defs:
        if d.item.gated and not d.item.is_test:
            d.via_compile = d.item.name

    # Where a name can come from, as the compiler reads it: the functions a module has, the names it imports, the modules it imports whole.
    module_defs = {}
    for d in defs:
        if not d.is_method and not d.item.is_test:
            module_defs.setdefault(d.item.modpath, {}).setdefault(d.item.name, []).append(d)

    def absolute(here, segments):
        """The path of a `use`, from the root of the crate: a tuple, or None for a path outside of it (std ...)."""
        head = segments[0] if segments else ""
        if head == "crate":
            return tuple(segments[1:])
        if head == "self":
            return tuple(here) + tuple(segments[1:])
        if head == "super":
            base, i = list(here), 0
            while i < len(segments) and segments[i] == "super":
                base, i = base[:-1], i + 1
            return tuple(base) + tuple(segments[i:])
        if head in ("std", "core", "alloc"):
            return None
        for candidate in (tuple(here) + tuple(segments), tuple(segments)):
            if candidate[:-1] in known_modules:
                return candidate
        return None

    imports = {}  # module -> ({name: [absolute path]}, [glob module])
    for sf, item in uses:
        explicit, globs = imports.setdefault(item.modpath, ({}, []))
        for segments, name in use_entries(sf.code[item.start : item.end]):
            if name == "*":
                target = absolute(item.modpath, segments)
                if target is not None and target in known_modules:
                    globs.append(target)
            else:
                target = absolute(item.modpath, segments)
                if target:
                    explicit.setdefault(name, []).append(target)

    def lookup_free(module, name, seen):
        """The functions that `name` can be in `module`: its own, the ones it imports by name, else the ones it imports with a glob."""
        if (module, name) in seen:
            return []
        seen.add((module, name))
        found = list(module_defs.get(module, {}).get(name, []))
        explicit, globs = imports.get(module, ({}, []))
        for target in explicit.get(name, []):
            found += lookup_free(target[:-1], target[-1], seen)
        if found:
            return found
        for glob in globs:
            found += lookup_free(glob, name, seen)
        return found

    def scope(d, how, qual, name):
        """The helpers a call can mean: the ones that its module can see; a module path; a type; a name that only one helper has."""
        found = [c for c in by_name.get(name, []) if c is not d and not c.item.is_test]
        if not found:
            return []
        if how == "method":
            if name in STD_METHODS:
                return []
            methods = [c for c in found if c.is_method]
            same = [c for c in methods if c.file is d.file]
            if same:
                return same
            return methods if len(methods) == 1 and every_method.get(name) == 1 else []
        if how == "path" and (qual == "Self" or qual[:1].isupper()):
            owner = d.owner if qual == "Self" else qual
            return [c for c in found if c.is_method and c.owner == owner]
        free = [c for c in found if not c.is_method]
        if how == "path":  # `module::name(`: the helpers of a module of that name (or of the module around this one)
            here = d.item.modpath
            if qual in ("self", "super"):
                want = here if qual == "self" else here[:-1]
                return [c for c in free if c.item.modpath == want]
            return [c for c in free if c.item.modpath[-1:] == (qual,)]
        seen_here = [c for c in lookup_free(d.item.modpath, name, set()) if c is not d and not c.item.is_test]
        if seen_here:
            return seen_here
        same = [c for c in free if c.file is d.file]
        if same:
            return same
        return free if len(free) == 1 and every_name.get(name) == 1 and name not in COMMON else []

    def callees(d, how, qual, name):
        found = scope(d, how, qual, name)
        # A helper that has a twin for Windows (`#[cfg(unix)] fn a` and `#[cfg(not(unix))] fn a`) is no ask of a Unix.
        if any(not c.item.gated for c in found):
            found = [c for c in found if not c.item.gated]
        return found

    static_marks.callees = callees  # for `--explain`
    changed = True
    while changed:
        changed = False
        for d in defs:
            if d.item.gated or d.portable:
                continue
            for how, qual, name in d.calls:
                for c in callees(d, how, qual, name):
                    if c.needs_compile() and d.via_compile is None:
                        d.via_compile, d.via_def, changed = name, c, True
                    elif c.carries() and d.via_runtime is None and not d.needs_compile():
                        d.via_runtime, d.via_def, changed = name, c, True

    marks = []
    for d in defs:
        item = d.item
        if already_handled(item) or d.portable:
            continue
        if item.is_test and d.needs_runtime():
            marks.append(Mark(d.file, item, item.test_attr_start, d.why(), "#[cfg(unix)]"))
        elif not item.is_test and d.needs_compile() and not d.item.gated:
            if d.in_trait_impl:  # the trait wants the method: the impl is the one thing that can go
                if notes is not None:
                    notes.append(f"{d.file.rel}:{d.file.line_of(item.start)}: `fn {item.name}` of an `impl {item.parent.name}` needs a Unix ({d.why()}); gate the whole impl by hand")
                continue
            marks.append(Mark(d.file, item, item.attr_start, d.why(), "#[cfg(unix)]"))
    for sf, item in others:
        if already_handled(item):
            continue
        body = sf.code[item.start : item.end]
        if PORTABLE.search(body):
            continue
        why = [name for name, rx in COMPILE if rx.search(body)]
        if why:
            marks.append(Mark(sf, item, item.attr_start, ", ".join(why), "#[cfg(unix)]"))
    if only:
        marks = [m for m in marks if any(o in m.file.rel for o in only)]
    return (marks, defs) if with_defs else marks


# ---------------------------------------------------------------------------------------------------------------------------------
# The two ways in that are not the markers: what the compiler refused, and what a run of the tests said.

ERROR_SHORT = re.compile(r"^(?P<file>[^\s:][^:]*?):(?P<line>\d+):(?P<col>\d+):\s+error")
ERROR_HEAD = re.compile(r"^error(?:\[E\d+\])?:\s+(?P<msg>.*)$")
ARROW = re.compile(r"^\s*-->\s+(?P<file>.*?):(?P<line>\d+):(?P<col>\d+)\s*$")


def read_errors(path):
    """[(file, line, message)] with the file as a path in `src/...` form."""
    out, pending = [], None
    with open(path, encoding="utf-8", errors="replace") as handle:
        for raw in handle:
            line = raw.rstrip("\r\n")
            m = ERROR_SHORT.match(line)
            if m:
                out.append((m.group("file").replace("\\", "/"), int(m.group("line")), line.split("error", 1)[1][:100]))
                continue
            m = ERROR_HEAD.match(line)
            if m:
                msg = m.group("msg")
                pending = None if msg.startswith(("could not compile", "aborting due to")) else msg
                continue
            if line.startswith("warning"):
                pending = None
                continue
            m = ARROW.match(line)
            if m and pending is not None:
                out.append((m.group("file").replace("\\", "/"), int(m.group("line")), pending[:100]))
                pending = None
    return out


GATEABLE = ("fn", "use", "const", "static", "struct", "enum", "union", "type", "impl")


def smallest_item(sf, line):
    best = None
    for item in sf.walk():
        if item.kind not in GATEABLE:
            continue
        if sf.line_of(item.start) <= line <= sf.line_of(max(item.end - 1, item.start)):
            if best is None or (item.end - item.start) <= (best.end - best.start):
                best = item
    return best


def error_marks(files, errors_path, notes):
    by_rel = {sf.rel: sf for sf in files}
    marks, seen = [], set()
    for rel, line, msg in read_errors(errors_path):
        rel = rel.lstrip("./")
        sf = by_rel.get(rel)
        if sf is None:
            notes.append(f"{rel}:{line}: not a file of src/ that a mod reaches; not marked ({msg.strip()})")
            continue
        item = smallest_item(sf, line)
        if item is None:
            notes.append(f"{rel}:{line}: no item holds this line; not marked ({msg.strip()})")
            continue
        if not item.test_code:
            notes.append(f"{rel}:{line}: in code that is not test code (`{item.kind} {item.name}`); a port, not a mark ({msg.strip()})")
            continue
        if already_handled(item):
            notes.append(f"{rel}:{line}: `{item.kind} {item.name}` is gated already and the error stays: it is outside the gate ({msg.strip()})")
            continue
        key = (rel, item.start)
        if key in seen:
            continue
        seen.add(key)
        anchor = item.test_attr_start if item.is_test else item.attr_start
        marks.append(Mark(sf, item, anchor, "the compiler: " + msg.strip(), "#[cfg(unix)]"))
    return marks


def name_marks(files, names_path, notes):
    tests = {}
    for sf in files:
        for item in sf.walk():
            if item.is_test and item.test_code:
                tests["::".join(item.modpath + (item.name,))] = (sf, item)
    marks = []
    with open(names_path, encoding="utf-8", errors="replace") as handle:
        for raw in handle:
            line = raw.rstrip("\r\n")
            if not line.strip() or line.startswith("#"):
                continue
            name, _, reason = line.partition("\t")
            name = name.strip()
            found = tests.get(name)
            if found is None:
                tails = [k for k in tests if k.endswith("::" + name.split("::")[-1]) and k.split("::")[-1] == name.split("::")[-1]]
                found = tests[tails[0]] if len(tails) == 1 else None
            if found is None:
                notes.append(f"{name}: no such test in the files that a mod reaches (or more than one with that name); not marked")
                continue
            sf, item = found
            if already_handled(item):
                continue
            reason = reason.strip().replace("\\", "\\\\").replace('"', "'")
            if reason:
                marks.append(Mark(sf, item, item.test_attr_start, "ignored on Windows: " + reason,
                                  f'#[cfg_attr(windows, ignore = "{reason}")]'))
            else:
                marks.append(Mark(sf, item, item.test_attr_start, "named by the run", "#[cfg(unix)]"))
    return marks


# ---------------------------------------------------------------------------------------------------------------------------------

def apply_marks(marks):
    """Put each mark's line above its attribute, in each file from the last place to the first, so that no offset moves."""
    by_file = {}
    for m in marks:
        by_file.setdefault(m.file, []).append(m)
    written = 0
    for sf, group in by_file.items():
        src = sf.src
        done = set()
        for m in sorted(group, key=lambda m: -m.offset):
            line_start = src.rfind("\n", 0, m.offset) + 1
            if (line_start, m.attribute) in done:
                continue
            done.add((line_start, m.attribute))
            indent = re.match(r"[ \t]*", src[line_start:m.offset]).group(0)
            src = src[:line_start] + indent + m.attribute + sf.eol + src[line_start:]
            written += 1
        with open(sf.path, "wb") as handle:
            handle.write(src.encode("utf-8", errors="surrogateescape"))
    return written


def main(argv=None):
    parser = argparse.ArgumentParser(description="Put #[cfg(unix)] on the tests that need a Unix (a dry run unless --do).")
    parser.add_argument("--root", default=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")))
    parser.add_argument("--do", action="store_true", help="write the marks (the default only says what would be marked)")
    parser.add_argument("--check", action="store_true", help="exit 1 when anything is left to mark")
    parser.add_argument("--errors", metavar="LOG", action="append", default=[], help="mark what the compiler of Windows refused (cargo's output)")
    parser.add_argument("--names", metavar="FILE", help="mark the tests that a run named: `module::name`, a tab and a reason to ignore it")
    parser.add_argument("--only", metavar="SUBSTRING", action="append", default=[], help="only the files whose path holds this text")
    parser.add_argument("--quiet", action="store_true", help="no line for each mark, only the totals")
    args = parser.parse_args(argv)

    files = read_crate(args.root)
    notes = []
    marks = []
    for log in args.errors:
        marks += error_marks(files, log, notes)
    if args.names:
        marks += name_marks(files, args.names, notes)
    if not args.errors and not args.names:
        marks = static_marks(files, args.only, notes=notes)
    elif args.only:
        marks = [m for m in marks if any(o in m.file.rel for o in args.only)]

    marks.sort(key=lambda m: (m.file.rel, m.offset))
    if not args.quiet:
        for m in marks:
            what = f"{m.item.kind} {m.item.name}" if m.item.kind != "use" else "use"
            print(f"{m.where():48s} {what}  [{m.why}]  -> {m.attribute}")
    for note in notes:
        print("note:", note)
    tests = sum(1 for m in marks if m.item.is_test)
    kinds = {}
    for m in marks:
        kinds[m.item.kind] = kinds.get(m.item.kind, 0) + 1
    shown = ", ".join(f"{n} {k}" for k, n in sorted(kinds.items(), key=lambda kv: -kv[1])) or "nothing"
    touched = len({m.file.rel for m in marks})
    print(f"{len(files)} files read; {len(marks)} marks ({shown}) in {touched} files; {tests} of them tests")
    if args.do:
        written = apply_marks(marks)
        print(f"written: {written} lines added, none taken away")
    else:
        print("a dry run: nothing is written; run again with --do")
    return 1 if args.check and marks else 0


if __name__ == "__main__":
    sys.exit(main())
