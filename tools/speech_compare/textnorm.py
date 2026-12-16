"""How the text of a recognizer is compared with what was said.

Everything here is pure: no files, no clock, no network. The rules are versioned
(`RULES_VERSION`) because a score only means something next to the rules that made it.

What is said is a list of words (the `say` text of a phrase). What comes back is a
string. Both go through `canon`, which makes the two spellings of the same thing equal:

- case, the letter `ё`, quotes and the punctuation at the edge of a word do not count;
- spoken symbols and written symbols meet in the written form: `src slash main dot rs`
  and `src/main.rs` are the same tokens;
- letters that were spelled one by one (`R S`) and the word they make (`rs`) are the same;
- the numbers of a phrase, listed with it, are digits on both sides (`thirty` and `30`).

Nothing else is forgiven: a wrong word, a missing word or a word that was added is an error.
"""

import math
import random
import re
import unicodedata

RULES_VERSION = 1

# A spoken word for a symbol that joins the word before it and the word after it.
SYMBOL_WORDS = {
    "dot": ".",
    "slash": "/",
    "backslash": "\\",
    "underscore": "_",
    "точка": ".",
    "слэш": "/",
    "слеш": "/",
    "бэкслэш": "\\",
    "подчеркивание": "_",
}

# A spoken word for a symbol that joins only the word after it (`dash dash help`).
PREFIX_WORDS = {"dash": "-"}

_EDGE = ".,!?;:\"'«»“”„‘’()[]{}…"
_DASHES = "\u2013\u2014\u2015"
_SINGLE_LATIN = re.compile(r"^[a-z]$")


def _words(text):
    """The lowercase words of `text` with the punctuation of the edges taken off."""
    text = unicodedata.normalize("NFKC", text).casefold().replace("ё", "е")
    for dash in _DASHES:
        text = text.replace(dash, " ")
    words = []
    for raw in text.split():
        word = raw.strip(_EDGE)
        if word:
            words.append(word)
    return words


def _numbers(words, numbers):
    """Replaces the spoken numbers of a phrase by digits, longest first.

    `numbers` is a list of `[spoken, digits]` pairs that belong to one phrase."""
    if not numbers:
        return words
    table = sorted(((_words(spoken), digits) for spoken, digits in numbers), key=lambda pair: -len(pair[0]))
    out = []
    at = 0
    while at < len(words):
        for spoken, digits in table:
            if spoken and words[at : at + len(spoken)] == spoken:
                out.append(digits)
                at += len(spoken)
                break
        else:
            out.append(words[at])
            at += 1
    return out


def _letters(words):
    """Joins a run of two or more single Latin letters into one word (`r s` is `rs`)."""
    out = []
    run = []
    for word in words + [""]:
        if _SINGLE_LATIN.match(word):
            run.append(word)
            continue
        if len(run) >= 2:
            out.append("".join(run))
        else:
            out.extend(run)
        run = []
        if word:
            out.append(word)
    return out


def _symbols(words):
    """Turns the spoken symbols into written ones and joins what they stand between."""
    out = []
    glue = False
    for word in words:
        symbol = SYMBOL_WORDS.get(word)
        prefix = PREFIX_WORDS.get(word)
        if symbol is not None:
            if out and not glue:
                out[-1] += symbol
            else:
                out.append(symbol)
            glue = True
        elif prefix is not None:
            if out and glue:
                out[-1] += prefix
            else:
                out.append(prefix)
            glue = True
        elif glue and out:
            out[-1] += word
            glue = False
        else:
            out.append(word)
    return out


def canon(text, numbers=None):
    """The tokens that two spellings of one utterance share."""
    return _symbols(_letters(_numbers(_words(text), numbers)))


def edit_counts(ref, hyp):
    """`(substitutions, deletions, insertions)` of the cheapest way from `ref` to `hyp`."""
    rows = len(ref) + 1
    cols = len(hyp) + 1
    cost = [[0] * cols for _ in range(rows)]
    for i in range(1, rows):
        cost[i][0] = i
    for j in range(1, cols):
        cost[0][j] = j
    for i in range(1, rows):
        for j in range(1, cols):
            same = 0 if ref[i - 1] == hyp[j - 1] else 1
            cost[i][j] = min(cost[i - 1][j - 1] + same, cost[i - 1][j] + 1, cost[i][j - 1] + 1)
    subs = dels = inss = 0
    i, j = len(ref), len(hyp)
    while i > 0 or j > 0:
        if i > 0 and j > 0 and cost[i][j] == cost[i - 1][j - 1] + (0 if ref[i - 1] == hyp[j - 1] else 1):
            if ref[i - 1] != hyp[j - 1]:
                subs += 1
            i -= 1
            j -= 1
        elif i > 0 and cost[i][j] == cost[i - 1][j] + 1:
            dels += 1
            i -= 1
        else:
            inss += 1
            j -= 1
    return subs, dels, inss


def score(said, heard, numbers=None):
    """What one sample says: the words that were said, and the three kinds of error."""
    ref = canon(said, numbers)
    hyp = canon(heard, numbers)
    subs, dels, inss = edit_counts(ref, hyp)
    return {"words": len(ref), "sub": subs, "del": dels, "ins": inss, "hyp_words": len(hyp)}


def kept_loosely(written, heard, numbers=None):
    """Whether the words of `written` stand together in `heard`, whatever the case and the spelling."""
    want = canon(written, numbers)
    have = canon(heard, numbers)
    if not want:
        return False
    return any(have[at : at + len(want)] == want for at in range(len(have) - len(want) + 1))


def kept_exactly(written, heard):
    """Whether `written` stands in `heard` letter for letter, as a whole word or run of words."""
    heard = unicodedata.normalize("NFC", heard)
    written = unicodedata.normalize("NFC", written)
    return re.search(r"(?<!\w)" + re.escape(written) + r"(?!\w)", heard) is not None


def percentile(values, share):
    """The value at `share` (0 to 1) by the nearest rank, or `None` for no values."""
    if not values:
        return None
    ordered = sorted(values)
    rank = max(1, math.ceil(share * len(ordered)))
    return ordered[min(rank, len(ordered)) - 1]


def error_rate(pairs):
    """The micro-average of `(errors, words)` pairs: every word counts once. `None` for no words."""
    words = sum(w for _, w in pairs)
    if words == 0:
        return None
    return sum(e for e, _ in pairs) / words


def bootstrap(pairs, rounds=1000, seed=1):
    """A 95 percent interval of `error_rate` by resampling the samples, the same on every run."""
    if not pairs or sum(w for _, w in pairs) == 0:
        return None
    rng = random.Random(seed)
    size = len(pairs)
    rates = []
    for _ in range(rounds):
        errors = words = 0
        for _ in range(size):
            e, w = pairs[rng.randrange(size)]
            errors += e
            words += w
        rates.append(errors / words if words else 0.0)
    rates.sort()
    return rates[int(0.025 * rounds)], rates[int(0.975 * rounds) - 1]


def paired_bootstrap(triples, rounds=1000, seed=1):
    """A 95 percent interval of the first error rate minus the second, on clips that both answered.

    `triples` are `(errors of the first, errors of the second, words)` per clip; the clips are resampled
    together, so what is easy or hard for both cancels out. The same on every run."""
    if not triples or sum(w for _, _, w in triples) == 0:
        return None
    rng = random.Random(seed)
    size = len(triples)
    gaps = []
    for _ in range(rounds):
        first = second = words = 0
        for _ in range(size):
            a, b, w = triples[rng.randrange(size)]
            first += a
            second += b
            words += w
        gaps.append((first - second) / words if words else 0.0)
    gaps.sort()
    return gaps[int(0.025 * rounds)], gaps[int(0.975 * rounds) - 1]
