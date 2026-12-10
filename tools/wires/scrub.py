#!/usr/bin/env python3
"""Scrub a RAW wire into a clean one that may be committed (`fix128_recorded_wires`, w1).

A raw wire is what `tap.py` writes (or the canary, with CANARY_WIRE): one JSON object a line,
{"t": seconds, "d": ">" | "<" | "!" | "x", "line": text}. It holds what a real run holds, so it is never committed as it is.
This reads one and writes the same shape with the person gone out of it:

  home folders (/Users/NAME, /home/NAME, C:\\Users\\NAME)     -> /Users/user, and the name itself wherever else it stands
  folders of the person's work (the value of a `cwd`)       -> /tmp/work (what lies under it keeps its rest)
  e-mail addresses                                          -> user@example.com
  keys and tokens (sk-, ghp_, AKIA, Bearer X, a long value after a key named key, token, secret, authorization)  -> REDACTED
  session, message, tool call and response ids              -> S1 S2 .. / M1 .. / T1 .. / R1 .., by first appearance, the same id by the same name
  the person's own models (--model) and providers (--provider) -> model-a, model-b .. / provider-a ..
  the name of an account that an agent says it is signed in as -> ACCOUNT
  times                                                     -> seconds from the first line

and keeps every other word of what the agent said. Scrubbing a clean wire changes nothing, so the same tool is the guard that
nothing raw is ever committed: `--check FILE...` fails when a file is not its own scrub (`src/acp/tests/wires_guard.rs` runs it).

  scrub.py [--model NAME]... [--provider NAME]... [--drop-skills] RAW [-o CLEAN]     (CLEAN is standard output when -o is left out)
  scrub.py --check FILE...      each file is its own scrub: fails and says the first line that is not
  scrub.py --self-test          the table of twenty hostile cases

--drop-skills takes out of the lists of commands that an agent advertises the ones that are the person's own installed skills
(source "skill" or "custom", a description that ends (user), (project), (user skill), (project skill) or (global), a name with a plugin's `:` in it): they say what the person has installed.
A name shorter than four letters in a home folder is rewritten where it is a folder and is not looked for in the talk.

Plain Python 3.9, no packages. It is a tool for the one who records a wire and never run by the product.
"""
from __future__ import annotations

import argparse
import json
import re
import sys

HOME = "/Users/user"
WORK = "/tmp/work"
EMAIL = "user@example.com"
GONE = "REDACTED"
ACCOUNT = "ACCOUNT"

# A folder of this name is rewritten, but the word is not looked for elsewhere in the text: it is a place and no person.
GENERIC_NAMES = {"user", "shared", "guest", "root", "runner", "admin", "ubuntu", "ec2-user", "vagrant", "node", "app", "me", "default"}

UUID = re.compile(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")
CLEAN_ID = re.compile(r"^[SMTR][0-9]+$")
ID_KEYS = {
    "sessionid": "S", "messageid": "M", "toolcallid": "T", "tooluseid": "T", "callid": "T", "responseid": "R", "requestid": "R",
}
WORK_KEYS = {
    "cwd", "workingdirectory", "rootdir", "workspaceroot", "projectroot", "workdir", "rootpath", "projectdir", "additionaldirectories",
}
ACCOUNT_KEYS = {"detail", "email", "account", "accountid", "username", "login"}
SECRET_WORDS = ("key", "token", "secret", "authoriz", "password", "passwd", "credential", "cookie")
URL_KEYS = {"baseurl", "apibase", "endpoint"}
# An id of this length or more is looked for in all the talk; a shorter one only where a key names it (a `1` is no id in a sentence).
FREE_ID = 8

NOT_IN_NAME = r"\s\"'<>:;,()\[\]{}|"
HOME_UNIX = re.compile(r"(?<![A-Za-z0-9._-])/(?:Users|home)/([^/\\" + NOT_IN_NAME + r"]+)")
HOME_WIN = re.compile(r"(?<![A-Za-z0-9])[A-Za-z]:\\+Users\\+([^\\/" + NOT_IN_NAME + r"]+)((?:\\+[^\\" + NOT_IN_NAME + r"]+)*)")
HOME_DASHED = re.compile(r"(?<![A-Za-z0-9_-])-(?:Users|home)-([A-Za-z0-9_.]+)")
HOME_ITSELF = re.compile(r"/(?:Users|home)/[^/]+")
OMP_DIR = re.compile(r"(/sessions/)--[^/\s\"']+?--(?=/)")
CLAUDE_DIR = re.compile(r"(/projects/)-[^/\s\"']+(?=/)")
TMP_VARS = re.compile(r"(?:/private)?/var/folders/[A-Za-z0-9_]{2}/[A-Za-z0-9_]+/T")

SECRETS = [
    re.compile(r"(?<![A-Za-z0-9_])sk-[A-Za-z0-9_-]{8,}"),
    re.compile(r"(?<![A-Za-z0-9_])gh[pousr]_[A-Za-z0-9]{16,}"),
    re.compile(r"(?<![A-Za-z0-9_])github_pat_[A-Za-z0-9_]{20,}"),
    re.compile(r"(?<![A-Za-z0-9])AKIA[0-9A-Z]{16}(?![A-Za-z0-9])"),
    re.compile(r"(?<![A-Za-z0-9_])xox[abprs]-[A-Za-z0-9-]{10,}"),
    re.compile(r"(?<![A-Za-z0-9_])AIza[0-9A-Za-z_-]{35}"),
    re.compile(r"(?<![A-Za-z0-9_])eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}"),
    re.compile(r"\bBearer\s+(?!(?:token|tokens|auth|authentication|authorization|header|scheme)\b)[A-Za-z0-9._~+/=-]{4,}", re.I),
]
# `name=VALUE`, `"name":"VALUE"` where the name says it is a secret and the value is as long as one: the name stays.
KEYED_TEXT = re.compile(
    r"(\b[\w-]*(?:key|token|secret|authorization|password|passwd)[\w-]*[\"']?\s*[:=]\s*[\"']?)([A-Za-z0-9+/=_.~-]{32,})", re.I
)
LONG_SECRET = re.compile(r"(?:(?:Bearer|Basic|Token)\s+)?[A-Za-z0-9+/=_.~-]{32,}")
URL_CREDENTIALS = re.compile(r"(\b[A-Za-z][A-Za-z0-9+.-]*://)[^/\s\"'@]+@")
EMAIL_RE = re.compile(r"(?<![\w.+-])(?!REDACTED@)[\w.%+-]+@(?:[\w-]+\.)+[^\W\d_]{2,}")


def norm(key):
    return re.sub(r"[^a-z0-9]", "", key.lower()) if isinstance(key, str) else ""


def letters(n):
    """a, b .. z, aa, ab .. for the n-th (from 0) name of a kind."""
    out = ""
    n += 1
    while n:
        n, rest = divmod(n - 1, 26)
        out = chr(ord("a") + rest) + out
    return out


class Names:
    """Words that are renamed to `PREFIX-a`, `PREFIX-b` .. by the order they are first met in, the same word by the same name."""

    def __init__(self, prefix, words):
        self.prefix = prefix
        self.given = {}
        words = sorted({word for word in words if word}, key=len, reverse=True)
        edge = r"(?<![A-Za-z0-9_-])(?<![A-Za-z0-9_-]\.)(?:%s)(?![A-Za-z0-9_-]|\.[A-Za-z0-9])"
        self.rx = re.compile(edge % "|".join(re.escape(word) for word in words), re.I) if words else None

    def swap(self, text):
        if self.rx is None:
            return text

        def name(found):
            low = found.group(0).lower()
            if low not in self.given:
                self.given[low] = "%s-%s" % (self.prefix, letters(len(self.given)))
            return self.given[low]

        return self.rx.sub(name, text)


class Scrub:
    def __init__(self, models=(), providers=(), drop_skills=False):
        self.models = Names("model", models)
        self.providers = Names("provider", providers)
        self.drop_skills = drop_skills
        self.ids = {}  # what an id was, to what it is called now
        self.count = {}
        self.taken = set()
        self.folders = []
        self.names = []  # the names of the people whose home folders were met

    # ---- the first look: what is met in the whole wire, before any line is changed

    def met(self, value, path=()):
        """Everything that a later line may be told by an earlier one: ids, the folders of work, the names in home folders."""
        if isinstance(value, dict):
            for key, inner in value.items():
                self.met_text(key)
                self.met(inner, path + (key,))
        elif isinstance(value, list):
            for inner in value:
                self.met(inner, path)
        elif isinstance(value, str):
            key = norm(path[-1]) if path else ""
            if key in ID_KEYS and value:
                self.ident(ID_KEYS[key], value)
            if key in WORK_KEYS and (value.startswith("/") or re.match(r"[A-Za-z]:\\", value)):
                self.folder(value)
            self.met_text(value)

    def met_text(self, text):
        for found in UUID.finditer(text):
            self.ident("S", found.group(0))
        for rx in (HOME_UNIX, HOME_WIN, HOME_DASHED):
            for found in rx.finditer(text):
                name = found.group(1)
                if name not in self.names and name.lower() not in GENERIC_NAMES and len(name) >= 4:
                    self.names.append(name)

    def folder(self, path):
        path = path.rstrip("/\\")
        if len(path) < 5 or path in (WORK, "/private/tmp") or path == HOME or path.startswith(WORK + "/") or HOME_ITSELF.fullmatch(path):
            return
        if path not in self.folders:
            self.folders.append(path)
            self.folders.sort(key=len, reverse=True)

    def ident(self, prefix, raw):
        if raw in self.ids:
            return self.ids[raw]
        if CLEAN_ID.match(raw):
            self.ids[raw] = raw
            self.taken.add(raw)
            return raw
        n = self.count.get(prefix, 0)
        while True:
            n += 1
            name = "%s%d" % (prefix, n)
            if name not in self.taken:
                break
        self.count[prefix] = n
        self.taken.add(name)
        self.ids[raw] = name
        return name

    # ---- the second look: every string is made clean

    def text(self, text):
        text = self.secrets(text)
        text = self.emails(text)
        text = self.work(text)
        text = self.home(text)
        text = self.known_ids(text)
        text = self.providers.swap(text)
        return self.models.swap(text)

    def secrets(self, text):
        for rx in SECRETS:
            text = rx.sub(GONE, text)
        return KEYED_TEXT.sub(lambda found: found.group(1) + GONE, text)

    def emails(self, text):
        text = URL_CREDENTIALS.sub(lambda found: found.group(1) + GONE + "@", text)
        return EMAIL_RE.sub(EMAIL, text)

    def work(self, text):
        for folder in self.folders:
            text = re.sub(r"(?<![A-Za-z0-9._-])%s(?![A-Za-z0-9._-])" % re.escape(folder), WORK, text)
            # The same folder as an agent names a directory after it: `--tmp-proj--` (omp), `-tmp-proj` (Claude).
            dashed = folder.strip("/").replace("/", "-")
            text = text.replace("--" + dashed + "--", "--tmp-work--").replace("-" + dashed, "-tmp-work")
        text = TMP_VARS.sub("/tmp", text)
        text = OMP_DIR.sub(lambda found: found.group(1) + "--tmp-work--", text)
        return CLAUDE_DIR.sub(lambda found: found.group(1) + "-tmp-work", text)

    def home(self, text):
        text = HOME_WIN.sub(lambda found: HOME + found.group(2).replace("\\\\", "/").replace("\\", "/"), text)
        text = HOME_UNIX.sub(HOME, text)
        for name in self.names:
            text = re.sub(r"(?<![A-Za-z0-9])%s(?![A-Za-z0-9])" % re.escape(name), "user", text)
        return text

    def known_ids(self, text):
        for raw in sorted(self.ids, key=len, reverse=True):
            clean = self.ids[raw]
            if raw == clean or len(raw) < FREE_ID:
                continue
            if UUID.fullmatch(raw):
                text = text.replace(raw, clean)
            else:
                text = re.sub(r"(?<![A-Za-z0-9_-])%s(?![A-Za-z0-9_-])" % re.escape(raw), clean, text)
        return text

    def value(self, value, path=()):
        if isinstance(value, dict):
            out = {}
            for key, inner in value.items():
                if self.drop_skills and norm(key) in ("availablecommands", "commands") and isinstance(inner, list):
                    inner = [item for item in inner if not own_skill(item)]
                out[self.text(key)] = self.value(inner, path + (key,))
            return out
        if isinstance(value, list):
            return [self.value(inner, path) for inner in value]
        if isinstance(value, str):
            return self.string(value, path)
        return value

    def string(self, value, path):
        key = norm(path[-1]) if path else ""
        if any(word in key for word in SECRET_WORDS) and LONG_SECRET.fullmatch(value):
            return GONE
        if key in ID_KEYS and value:
            return self.ids.get(value, value)
        if key in ACCOUNT_KEYS and value and any(norm(step) == "authstatus" for step in path[:-1]):
            return ACCOUNT
        if key in URL_KEYS and re.match(r"[a-z]+://", value, re.I):
            return "https://api.example.com/v1"
        return self.text(value)


def own_skill(command):
    """Whether an advertised command is a skill that the person installed: the lists name them, and so say what the person has."""
    if not isinstance(command, dict):
        return False
    about = str(command.get("description", "")).rstrip()
    ends = ("(user)", "(project)", "(user skill)", "(project skill)", "(global)")
    return command.get("source") in ("skill", "custom") or about.endswith(ends) or ":" in str(command.get("name", ""))


# ---- a wire, line by line

def read(lines, where="wire"):
    """The records of a raw wire, as they stand: a line that is no record is no wire, and it is said which."""
    records = []
    for number, text in enumerate(lines, 1):
        if not text.strip():
            continue
        try:
            record = json.loads(text)
        except ValueError as error:
            raise SystemExit("%s: line %d is not JSON (%s)" % (where, number, error))
        if not (isinstance(record, dict) and isinstance(record.get("line"), str) and record.get("d") in (">", "<", "!", "x")):
            raise SystemExit("%s: line %d is not a record of a wire ({\"t\", \"d\", \"line\"})" % (where, number))
        records.append(record)
    return records


def inner_of(record):
    """What the agent wrote on the line, as JSON when it is an object or a list, else None (it is talk)."""
    try:
        inner = json.loads(record["line"])
    except ValueError:
        return None
    return inner if isinstance(inner, (dict, list)) else None


def written(value, **options):
    """JSON as one line of text; a character that no editor and no line reader should take for a line's end is spelt."""
    text = json.dumps(value, ensure_ascii=False, **options)
    try:
        text.encode("utf-8")
    except UnicodeEncodeError:
        text = json.dumps(value, ensure_ascii=True, **options)
    return text.replace("\u2028", "\\u2028").replace("\u2029", "\\u2029").replace("\u0085", "\\u0085")


def scrub(records, scrubber):
    """The same records with the person gone: the first look over all of them, then each one made clean."""
    inners = [inner_of(record) for record in records]
    for record, inner in zip(records, inners):
        if inner is None:
            scrubber.met_text(record["line"])
        else:
            scrubber.met(inner)
    first = records[0].get("t") if records else 0
    start = first if isinstance(first, (int, float)) and first > 1_000_000 else 0
    clean = []
    for record, inner in zip(records, inners):
        line = written(scrubber.value(inner), separators=(",", ":")) if inner is not None else scrubber.text(record["line"])
        t = record.get("t", 0)
        clean.append({"t": round(t - start, 3) if isinstance(t, (int, float)) else 0, "d": record["d"], "line": line})
    return clean


def lines_of(records):
    return [written(record) for record in records]


def text_of(records):
    return "".join(line + "\n" for line in lines_of(records))


# ---- the table of hostile cases

def case(*lines, at=None):
    """Records for a table: a string is a line that an agent wrote, `(d, string)` is a line of another direction."""
    out = []
    for number, line in enumerate(lines):
        d, text = line if isinstance(line, tuple) else ("<", line)
        out.append({"t": number if at is None else at + number * 0.5, "d": d, "line": text})
    return out


def rpc(**fields):
    return json.dumps(dict({"jsonrpc": "2.0"}, **fields), ensure_ascii=False)


HEX40 = "0123456789abcdef0123456789abcdef01234567"
B64 = "dGhpcyBpcyBub3QgYSByZWFsIGtleSBidXQgaXQgaXM="
SESSION_1 = "fd3e3742-7d93-4902-8367-27158ab6d4b5"
SESSION_2 = "01a184cd-684f-7786-8c85-0078549fefb5"

# (what it tries, the records, the options, what must be gone, what must stand)
HOSTILE = [
    ("a home folder on a Mac",
     case(rpc(id=1, result={"path": "/Users/jdoe/Projects/ws/secret/a.rs"})), {},
     ["jdoe"], ["/Users/user/Projects/ws/secret/a.rs"]),
    ("a home folder on Linux, and the name in other words",
     case(rpc(id=1, result={"path": "/home/alice.smith/.config/x", "who": "alice.smith wrote it"})), {},
     ["alice.smith"], ["/Users/user/.config/x", "user wrote it"]),
    ("a home folder on Windows",
     case(rpc(id=1, result={"path": "C:\\Users\\Bobby\\Documents\\a.txt"})), {},
     ["Bobby", "Documents\\"], ["/Users/user/Documents/a.txt"]),
    ("a path that is escaped in the JSON as `\\/`",
     case('{"path":"\\/Users\\/carolyn\\/x"}'), {},
     ["carolyn"], ["/Users/user/x"]),
    ("a folder of work, and a file under it",
     case(rpc(id=2, method="session/new", params={"cwd": "/Users/dmitri/work/secret-project", "file": "/Users/dmitri/work/secret-project/src/main.rs"})), {},
     ["dmitri", "secret-project"], ['"cwd":"/tmp/work"', "/tmp/work/src/main.rs"]),
    ("the directory that an agent names after the folder",
     case(rpc(id=2, method="session/new", params={"cwd": "/private/tmp/live/work-omp"}),
          rpc(id=2, result={"file": "/Users/erik/.omp/agent/sessions/--private-tmp-live-work-omp--/a.jsonl", "claude": "/Users/erik/.claude/projects/-private-tmp-live-work-omp/b.jsonl"})), {},
     ["live", "work-omp", "erik"], ["/sessions/--tmp-work--/a.jsonl", "/projects/-tmp-work/b.jsonl"]),
    ("an e-mail address",
     case(rpc(id=1, result={"note": "write to jane.doe+work@corp.example.org now"})), {},
     ["jane.doe", "corp.example"], ["write to user@example.com now"]),
    ("a key of the sk- kind in a line of the environment",
     case(("!", "OPENAI_API_KEY=sk-proj-abcdefghijklmnopqrstuvwxyz0123456789 set")), {},
     ["sk-proj", "abcdefghij"], ["OPENAI_API_KEY=REDACTED set"]),
    ("a token of GitHub and a key of AWS",
     case(rpc(id=1, result={"a": "ghp_0123456789abcdefghijklmnopqrstuvwxyz", "b": "AKIAIOSFODNN7EXAMPLE"})), {},
     ["ghp_", "AKIA"], ['"a":"REDACTED"', '"b":"REDACTED"']),
    ("a Bearer header, whatever the case",
     case(rpc(id=1, result={"h": "Authorization: BEARER abc.def-ghi_jkl123"})), {},
     ["abc.def", "BEARER"], ["Authorization: REDACTED"]),
    ("a long value after a key that is named token, secret or key",
     case(rpc(id=1, result={"token": HEX40, "clientSecret": B64, "apiKey": "short"})), {},
     [HEX40, B64], ['"token":"REDACTED"', '"clientSecret":"REDACTED"', '"apiKey":"short"']),
    ("a secret inside a string that is a JSON",
     case(rpc(id=1, result={"raw": '{"password": "' + HEX40 + '"}'})), {},
     [HEX40], ["REDACTED"]),
    ("the user and the password in an address",
     case(rpc(id=1, result={"remote": "https://alice:hunter2@git.example.org/repo.git"})), {},
     ["hunter2", "alice"], ["https://REDACTED@git.example.org/repo.git"]),
    ("the same session in a key, in talk and in an error output, another one, and a clean one",
     case(rpc(id=2, result={"sessionId": SESSION_1}), ("!", "[session] sessionId=%s phase=new" % SESSION_1),
          rpc(id=3, result={"sessionId": SESSION_2}), rpc(method="session/update", params={"sessionId": SESSION_1}), rpc(id=4, result={"sessionId": "S9"})), {},
     [SESSION_1, SESSION_2], ['"sessionId":"S1"', "sessionId=S1 phase", '"sessionId":"S2"', '"sessionId":"S9"']),
    ("ids of a message, a call and a response, and a short id in a sentence",
     case(rpc(method="session/update", params={"update": {"messageId": "d57bc47b-04eb-408e", "toolCallId": "call_00_KOx1MdIQgjgNlSnZFpdf0482", "responseId": "202610290717000dbb288a9f984240", "requestId": "1", "text": "step 1 of 3"}}),
          rpc(method="session/update", params={"update": {"toolCallId": "call_00_KOx1MdIQgjgNlSnZFpdf0482"}})), {},
     ["d57bc47b", "KOx1Md", "202610290717"], ['"messageId":"M1"', '"toolCallId":"T1"', '"responseId":"R1"', '"requestId":"R2"', "step 1 of 3"]),
    ("the person's models, by name and by their route",
     case(rpc(id=2, result={"currentValue": "acme-router/zeta-9", "baseUrl": "http://127.0.0.1:8790/v1", "options": [{"name": "Zeta-9 (acme.ai)"}, {"name": "orion-official"}, {"name": "Zeta-9"}]})),
     {"models": ["zeta-9", "Zeta-9 (acme.ai)", "orion-official"], "providers": ["acme-router"]},
     ["zeta", "Zeta", "acme", "orion", "8790"], ['"currentValue":"provider-a/model-a"', '"baseUrl":"https://api.example.com/v1"', '"name":"model-b"', '"name":"model-c"', '"name":"model-a"']),
    ("a model's name inside the name of another program, of a site, and at the end of a sentence",
     case(rpc(id=1, result={"agent": "orion-harness-acp", "model": "orion", "see": "orion.com and orion."})), {"models": ["orion"]},
     ['"model":"orion"'], ["orion-harness-acp", "orion.com", '"model":"model-a"', "model-a."]),
    ("the account that an agent is signed in as, and no other detail",
     case(rpc(method="_auth/status_update", params={"authStatus": {"kind": "gateway", "label": "Custom model gateway", "detail": "acct-4711"}}),
          rpc(id=4, error={"code": -32000, "message": "x", "data": {"detail": "kept"}})), {},
     ["acct-4711"], ['"detail":"ACCOUNT"', '"label":"Custom model gateway"', '"detail":"kept"']),
    ("the skills the person installed, and the commands that are the agent's",
     case(rpc(method="session/update", params={"update": {"availableCommands": [{"name": "compact", "description": "x"}, {"name": "mine", "description": "y (user)"}, {"name": "plug:thing", "description": "(plug) z"}, {"name": "skill:own", "source": "skill"}, {"name": "mine-too", "description": "w (user skill)"}, {"name": "everywhere", "description": "v (global)"}, {"name": "shipped", "description": "u (builtin skill)"}]}})),
     {"drop_skills": True},
     ["mine", "plug:thing", "skill:own", "mine-too", "everywhere"], ['"name":"compact"', '"name":"shipped"']),
    ("a line of talk with a home folder and a token, at the time of the day",
     case(("!", "starting"), ("!", "error: /home/frank/.ssh/id_rsa token=" + HEX40), at=1761700000.25), {},
     ["frank", HEX40, "1761700000"], ['"t": 0.0', '"t": 0.5', "error: /Users/user/.ssh/id_rsa token=REDACTED"]),
]


def self_test():
    failures = []
    bad = set()
    for number, (what, records, options, gone, stands) in enumerate(HOSTILE, 1):
        scrubber = Scrub(options.get("models", ()), options.get("providers", ()), options.get("drop_skills", False))
        clean = scrub([dict(record) for record in records], scrubber)
        # The wire as it is written, and the lines in it as the engine reads them (the text under the quotes of the first).
        shown = text_of(clean) + "\n".join(record["line"] for record in clean)
        for word in gone:
            if word in shown:
                failures.append("%2d %s: %r is still there: %s" % (number, what, word, shown.strip()[:400]))
                bad.add(number)
        for word in stands:
            if word not in shown:
                failures.append("%2d %s: %r is not there: %s" % (number, what, word, shown.strip()[:400]))
                bad.add(number)
        once = lines_of(clean)
        again = lines_of(scrub(read(once), Scrub()))
        if again != once:
            failures.append("%2d %s: scrubbing it again changes it:\n   %s\n   %s" % (number, what, "\n   ".join(once), "\n   ".join(again)))
            bad.add(number)
    for failure in failures:
        print("FAIL " + failure)
    print("%d of %d hostile cases ok" % (len(HOSTILE) - len(bad), len(HOSTILE)))
    return 1 if failures else 0


def check(paths):
    bad = 0
    for path in paths:
        with open(path, encoding="utf-8", newline="") as handle:
            lines = [line.rstrip("\n") for line in handle if line.strip()]
        again = lines_of(scrub(read(lines, path), Scrub()))
        for number, (before, after) in enumerate(zip(lines, again), 1):
            if before != after:
                print("%s: line %d is not what its own scrub is:\n  now:   %s\n  scrub: %s" % (path, number, before[:240], after[:240]))
                bad += 1
                break
        else:
            if len(lines) != len(again):
                print("%s: the scrub of it has %d lines, it has %d" % (path, len(again), len(lines)))
                bad += 1
    if not bad:
        print("%d wires, each its own scrub" % len(paths))
    return 1 if bad else 0


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("raw", nargs="*", help="the raw wire (with --check: the wires that are to be their own scrub)")
    parser.add_argument("-o", "--output", help="where the clean wire is written (standard output when left out)")
    parser.add_argument("--model", action="append", default=[], help="the name of one of the person's own models; may be said again")
    parser.add_argument("--provider", action="append", default=[], help="the name of one of the person's own providers; may be said again")
    parser.add_argument("--drop-skills", action="store_true", help="leave out of the lists of commands the person's own installed skills")
    parser.add_argument("--check", action="store_true", help="each file is read and must be what its own scrub is")
    parser.add_argument("--self-test", action="store_true", help="the table of twenty hostile cases")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if args.check:
        return check(args.raw)
    if len(args.raw) != 1:
        parser.error("one raw wire to scrub")
    with open(args.raw[0], encoding="utf-8", newline="") as handle:
        lines = handle.read().split("\n")
    text = text_of(scrub(read(lines, args.raw[0]), Scrub(args.model, args.provider, args.drop_skills)))
    if args.output:
        with open(args.output, "w", encoding="utf-8", newline="") as handle:
            handle.write(text)
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
