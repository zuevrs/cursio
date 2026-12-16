"""Scores a results file against the phrases and writes the comparison as text.

Reads only what the runner wrote and the phrase file. A cell that was not measured is shown as `unknown`:
there is no default, no guess and no number carried over from another arm.
"""

import collections
import itertools

import textnorm

UNKNOWN = "unknown"

# A gap that no person or administrator can close on this computer. Every other gap is only "unavailable": something
# was not installed, allowed, staged or turned on. A probe may also say `"supported": false` for a code of its own.
UNSUPPORTED_GAPS = {"language_unsupported", "device_unsupported", "needs_newer_system"}


def said(phrase):
    """The words that were spoken in a phrase, in order: the voice segments, without the pauses."""
    return " ".join(value for tag, value in phrase.get("say", []) if tag != "pause")


def sample_row(phrase, item):
    """What one reported sample says: its status, its errors, and what it kept of what must survive."""
    row = {"id": phrase["id"], "status": item["status"], "kind": phrase["kind"], "split": phrase["split"], "lang": phrase["lang"]}
    text = item.get("text") or ""
    if item["status"] != "ok":
        row["keep"] = [{"kind": kind, "exact": False, "loose": False} for kind, _ in phrase.get("keep", [])]
        return row
    if phrase["kind"] == "silence":
        row["silence_words"] = len(textnorm.canon(text))
        return row
    numbers = phrase.get("numbers")
    row.update(textnorm.score(said(phrase), text, numbers))
    row["empty"] = not textnorm.canon(text)
    row["keep"] = [
        {"kind": kind, "exact": textnorm.kept_exactly(written, text), "loose": textnorm.kept_loosely(written, text, numbers)}
        for kind, written in phrase.get("keep", [])
    ]
    return row


def _rate(hit, total):
    return None if not total else hit / total


def _pct(value):
    return UNKNOWN if value is None else "%.1f%%" % (100.0 * value)


def _ms(value):
    return UNKNOWN if value is None else "%d" % round(value)


def _num(value, digits=1):
    return UNKNOWN if value is None else ("%." + str(digits) + "f") % value


def _bucket_summary(rows):
    """The numbers of one group of scored samples (one language and split of one arm)."""
    speech = [row for row in rows if row["kind"] != "silence"]
    silence = [row for row in rows if row["kind"] == "silence"]
    ok = [row for row in speech if row["status"] == "ok"]
    pairs = [(row["sub"] + row["del"] + row["ins"], row["words"]) for row in ok]
    keep = collections.defaultdict(lambda: [0, 0, 0])
    for row in speech:
        for item in row.get("keep", []):
            keep[item["kind"]][0] += 1 if item["exact"] else 0
            keep[item["kind"]][1] += 1 if item["loose"] else 0
            keep[item["kind"]][2] += 1
    lost = [row for row in speech if row["status"] != "ok"]
    interval = textnorm.bootstrap(pairs)
    return {
        "samples": len(speech),
        "failed": len(lost),
        "empty": sum(1 for row in ok if row["empty"]),
        "words": sum(w for _, w in pairs),
        "sub": sum(row["sub"] for row in ok),
        "del": sum(row["del"] for row in ok),
        "ins": sum(row["ins"] for row in ok),
        "wer": textnorm.error_rate(pairs),
        "wer_interval": interval,
        "exact_sentences": sum(1 for row in ok if row["sub"] + row["del"] + row["ins"] == 0),
        "ok": len(ok),
        "keep": {kind: tuple(values) for kind, values in sorted(keep.items())},
        "silence_samples": len([row for row in silence]),
        "silence_failed": len([row for row in silence if row["status"] != "ok"]),
        "silence_nonempty": len([row for row in silence if row["status"] == "ok" and row["silence_words"] > 0]),
        "silence_words": sum(row.get("silence_words", 0) for row in silence if row["status"] == "ok"),
    }


def summarize_arm(arm, phrases):
    """The summary of one arm: scores by locale, bucket and split; timing; cold starts; resources; failures."""
    scores = collections.defaultdict(list)
    warm_final = collections.defaultdict(list)
    warm_rtf = collections.defaultdict(list)
    first_partial = collections.defaultdict(list)
    texts = collections.defaultdict(dict)
    rows = {}
    drift = collections.defaultdict(lambda: [0, 0])
    requested = ok_count = 0
    runs = collections.defaultdict(list)
    for run in arm.get("runs", []):
        lang = run["lang"]
        runs[run["mode"]].append(run)
        for item in run["results"]:
            requested += 1
            ok_count += 1 if item["status"] == "ok" else 0
        if run["mode"] != "warm":
            continue
        top = max((item.get("pass", 1) for item in run["results"]), default=1)
        for item in run["results"]:
            phrase = phrases.get(item.get("id"))
            if phrase is None:
                continue
            number = item.get("pass", 1)
            if number == 1:
                row = sample_row(phrase, item)
                scores[(lang, phrase["lang"], phrase["split"])].append(row)
                rows[(lang, phrase["id"])] = row
                texts[(lang, phrase["id"])][1] = item.get("text") if item["status"] == "ok" else None
            else:
                texts[(lang, phrase["id"])][number] = item.get("text") if item["status"] == "ok" else None
            timed = number >= 2 if top >= 2 else number == 1
            if item["status"] == "ok" and phrase["kind"] != "silence" and timed and item.get("final_ms") is not None:
                warm_final[lang].append(item["final_ms"])
                if item.get("audio_ms"):
                    warm_rtf[lang].append(item["final_ms"] / item["audio_ms"])
                if item.get("first_partial_ms") is not None:
                    first_partial[lang].append(item["first_partial_ms"])
    for (lang, pid), by_pass in texts.items():
        if len(by_pass) >= 2:
            drift[lang][1] += 1
            if len({value for value in by_pass.values()}) > 1:
                drift[lang][0] += 1
    summary = {
        "rows": rows,
        "scores": {key: _bucket_summary(group) for key, group in sorted(scores.items())},
        "warm_final_p50": {lang: textnorm.percentile(values, 0.5) for lang, values in warm_final.items()},
        "warm_final_p95": {lang: textnorm.percentile(values, 0.95) for lang, values in warm_final.items()},
        "warm_rtf_p50": {lang: textnorm.percentile(values, 0.5) for lang, values in warm_rtf.items()},
        "first_partial_p50": {lang: textnorm.percentile(values, 0.5) for lang, values in first_partial.items()},
        "first_partial_p95": {lang: textnorm.percentile(values, 0.95) for lang, values in first_partial.items()},
        "drift": {lang: tuple(values) for lang, values in drift.items()},
        "requested": requested,
        "ok": ok_count,
        "cold": _cold(runs.get("cold", [])),
        "warm_runs": [
            {
                "lang": run["lang"],
                "wall_ms": run["wall_ms"],
                "startup_ms": run["spawn_to_header_ms"],
                "load_ms": (run["header"] or {}).get("load_ms"),
                "cpu_s": None if run["cpu_user_s"] is None else round(run["cpu_user_s"] + (run["cpu_sys_s"] or 0), 2),
                "peak_rss_mb": run["peak_rss_mb"],
                "timed_out": run["timed_out"],
                "exit_code": run["exit_code"],
                "unavailable": run["unavailable"],
            }
            for run in runs.get("warm", [])
        ],
    }
    return summary


def _cold(runs):
    if not runs:
        return None
    starts = [run["spawn_to_header_ms"] for run in runs if run["spawn_to_header_ms"] is not None]
    first = []
    for run in runs:
        got = [item["arrival_ms"] for item in run["results"] if item["status"] == "ok" and item.get("arrival_ms") is not None]
        if got:
            first.append(got[0])
    return {
        "runs": len(runs),
        "failed": sum(1 for run in runs if not all(item["status"] == "ok" for item in run["results"])),
        "first_ever_startup_ms": starts[0] if starts else None,
        "startup_p50_ms": textnorm.percentile(starts, 0.5),
        "startup_max_ms": max(starts) if starts else None,
        "first_text_p50_ms": textnorm.percentile(first, 0.5),
        "first_text_max_ms": max(first) if first else None,
        "peak_rss_mb": max((run["peak_rss_mb"] for run in runs if run["peak_rss_mb"] is not None), default=None),
    }


def render(results, phrases, split=None):
    """The whole comparison as Markdown. `split` limits the scores to `dev` or `heldout`; `None` shows both."""
    meta = results.get("meta", {})
    out = ["# Speech recognition comparison", ""]
    arms = results.get("arms", {})
    simulated = [name for name, arm in arms.items() if arm.get("provenance") == "simulated"]
    if simulated:
        out += [
            "> PLUMBING ONLY: %s ran a stand-in, not a real engine. These numbers show that the tools work and say nothing about any engine."
            % ", ".join(sorted(simulated)),
            "",
        ]
    machines = sorted({arm["machine"] for arm in arms.values() if arm.get("machine")})
    one_machine = len(machines) == 1
    out += [
        "Scoring rules version %s. Made %s." % (meta.get("rules_version", UNKNOWN), meta.get("when", UNKNOWN)),
        "Computer: %s." % (machines[0] if one_machine else "several, named under each arm" if machines else UNKNOWN),
        "Audio: %s." % meta.get("corpus", UNKNOWN),
        "Every `unknown` cell was not measured. Timing of an offline engine has no first partial.",
        "",
    ]
    out += _availability(arms)
    summaries = {name: summarize_arm(arm, phrases) for name, arm in arms.items()}
    for name, arm in sorted(arms.items()):
        out += _render_arm(name, arm, summaries[name], split, show_machine=not one_machine)
    out += _same_clips(summaries, split)
    return "\n".join(out) + "\n"


def _availability(arms):
    """What could run on this computer, kept apart from how well it did: a row for each arm and locale."""
    rows = []
    dictation = set()
    for name, arm in sorted(arms.items()):
        for lang, probe in sorted(arm.get("probes", {}).items()):
            can = bool(probe.get("available"))
            unsupported = probe.get("supported") is False or probe.get("gap") in UNSUPPORTED_GAPS
            kind = "-" if can else "unsupported" if unsupported else "unavailable"
            rows.append(
                "| %s | %s | %s | %s | %s | %s |"
                % (name, lang, "yes" if can else "no", kind, "-" if can else probe.get("gap", UNKNOWN), probe.get("reason", UNKNOWN))
            )
            details = probe.get("details") or {}
            if details.get("dictation"):
                dictation.add((details["dictation"], details.get("dictation_source") == "fixture"))
    if not rows:
        return []
    out = ["## Availability", "", "| Arm | Locale | Can run here | Kind | Gap | Why |", "|---|---|---|---|---|---|"] + rows + [""]
    for state, fixture in sorted(dictation, key=lambda item: (item[1], item[0])):
        said_by = " (a test fixture said so; the real setting was not read)" if fixture else ""
        if state == "off":
            out.append(
                "System Dictation is OFF%s. The older Mac recognizer cannot run until the person turns it on, and this tool "
                "only reads the setting, so that arm has no numbers here." % said_by
            )
        elif state == "on":
            out.append("System Dictation is on%s (read, not changed)." % said_by)
        else:
            out.append("System Dictation: the computer did not say%s." % said_by)
    out += [
        "Every arm stands on its own: an arm that cannot run does not stop the others, and the local engine needs only its own files "
        "(no Dictation, no permission, no network). Arms are set side by side only on clips that both answered, in the last section.",
        "",
    ]
    return out


def _same_clips(summaries, split):
    """Pairs of arms on the clips that both answered, per locale; a clip that only one answered is counted, not scored."""
    out = []
    for first, second in itertools.combinations(sorted(summaries), 2):
        rows_a, rows_b = summaries[first]["rows"], summaries[second]["rows"]
        for lang in sorted({key[0] for key in rows_a} & {key[0] for key in rows_b}):
            both, one = [], 0
            for key, row_a in sorted(rows_a.items()):
                row_b = rows_b.get(key)
                if key[0] != lang or row_b is None or row_a["kind"] == "silence" or (split and row_a["split"] != split):
                    continue
                if row_a["status"] == "ok" and row_b["status"] == "ok":
                    both.append((row_a["sub"] + row_a["del"] + row_a["ins"], row_b["sub"] + row_b["del"] + row_b["ins"], row_a["words"]))
                elif row_a["status"] == "ok" or row_b["status"] == "ok":
                    one += 1
            if not both:
                continue
            gap = textnorm.paired_bootstrap(both)
            out.append(
                "| %s | %s | %s | %d | %d | %s | %s | %s |"
                % (
                    lang,
                    first,
                    second,
                    len(both),
                    one,
                    _pct(textnorm.error_rate([(a, w) for a, _, w in both])),
                    _pct(textnorm.error_rate([(b, w) for _, b, w in both])),
                    UNKNOWN if gap is None else "%+.1f to %+.1f points" % (100.0 * gap[0], 100.0 * gap[1]),
                )
            )
    head = ["## Same clips", ""]
    if not out:
        return head + ["Unknown: no two arms answered the same clips, so nothing is set side by side.", ""]
    return head + [
        "Only clips that both arms answered are scored here; a clip that only one arm answered is counted in its own column and is not scored.",
        "A negative gap means the first arm made fewer errors. An interval that holds 0 is a gap this small corpus cannot show.",
        "",
        "| Locale | First arm | Second arm | Both answered | Only one answered | WER of first | WER of second | First minus second (95%) |",
        "|---|---|---|---|---|---|---|---|",
    ] + out + [""]


def _render_arm(name, arm, summary, split, show_machine=False):
    out = ["## %s" % name, ""]
    kind = arm.get("provenance", UNKNOWN)
    out.append("Source: %s. Result kind: %s.%s" % (arm.get("adapter", UNKNOWN), "no engine answered" if kind == "none" else kind, " Computer: %s." % arm.get("machine", UNKNOWN) if show_machine else ""))
    header = next((run["header"] for run in arm.get("runs", []) if run.get("header")), None)
    if header:
        out.append("Engine: %s." % header.get("engine", UNKNOWN))
        if (header.get("details") or {}).get("commit_matches_pin") is False:
            out.append("NOTE: the engine's commit is %s, which is not the pinned one." % header["details"].get("native_commit", UNKNOWN))
    for lang, probe in sorted(arm.get("probes", {}).items()):
        state = "available" if probe.get("available") else "NOT available"
        out.append("- Locale %s: %s. %s" % (lang, state, probe.get("reason", "")))
    out.append("")
    if summary["requested"] == 0:
        out += ["Nothing was run.", ""]
        return out
    out.append("Samples reported ok: %d of %d requested." % (summary["ok"], summary["requested"]))
    out.append("")
    rows = ["| Locale | Audio | Split | Samples | Failed | Empty | WER | 95% interval | Sub/Del/Ins | Exact sentences |", "|---|---|---|---|---|---|---|---|---|---|"]
    for (lang, bucket, part), cell in summary["scores"].items():
        if split and part != split:
            continue
        if cell["samples"] == 0:
            continue
        interval = cell["wer_interval"]
        rows.append(
            "| %s | %s | %s | %d | %d | %d | %s | %s | %d/%d/%d | %d of %d |"
            % (
                lang,
                bucket,
                part,
                cell["samples"],
                cell["failed"],
                cell["empty"],
                _pct(cell["wer"]),
                UNKNOWN if interval is None else "%s to %s" % (_pct(interval[0]), _pct(interval[1])),
                cell["sub"],
                cell["del"],
                cell["ins"],
                cell["exact_sentences"],
                cell["ok"],
            )
        )
    out += rows + [""]
    keeps = ["| Locale | Audio | Split | Kind | Exact (letter for letter) | Loose (any case or spelling) |", "|---|---|---|---|---|---|"]
    wrote_keep = False
    for (lang, bucket, part), cell in summary["scores"].items():
        if split and part != split:
            continue
        for kind, (exact, loose, total) in cell["keep"].items():
            wrote_keep = True
            keeps.append("| %s | %s | %s | %s | %d of %d | %d of %d |" % (lang, bucket, part, kind, exact, total, loose, total))
    if wrote_keep:
        out += keeps + [""]
    quiet = ["| Locale | Split | Silent clips | Failed | Answered with words | Words invented |", "|---|---|---|---|---|---|"]
    wrote_quiet = False
    for (lang, bucket, part), cell in summary["scores"].items():
        if (split and part != split) or cell["silence_samples"] == 0:
            continue
        wrote_quiet = True
        quiet.append("| %s | %s | %d | %d | %d | %d |" % (lang, part, cell["silence_samples"], cell["silence_failed"], cell["silence_nonempty"], cell["silence_words"]))
    if wrote_quiet:
        out += quiet + [""]
    timing = ["| Locale | Final text p50 (ms) | p95 (ms) | Time per audio second | First partial p50 (ms) | Same text on repeat |", "|---|---|---|---|---|---|"]
    for lang in sorted({key[0] for key in summary["scores"]}):
        drift = summary["drift"].get(lang)
        timing.append(
            "| %s | %s | %s | %s | %s | %s |"
            % (
                lang,
                _ms(summary["warm_final_p50"].get(lang)),
                _ms(summary["warm_final_p95"].get(lang)),
                _num(summary["warm_rtf_p50"].get(lang), 2),
                _ms(summary["first_partial_p50"].get(lang)) if summary["first_partial_p50"].get(lang) is not None else "n/a",
                UNKNOWN if not drift else "%d of %d differ" % drift,
            )
        )
    out += ["Warm timing: after the first pass, the engine already loaded.", ""] + timing + [""]
    cold = summary["cold"]
    if cold:
        out += [
            "Cold starts (a new process each time; the system file cache is not emptied): %d runs, %d with a failure." % (cold["runs"], cold["failed"]),
            "- First ever start to ready: %s ms; median %s ms; slowest %s ms." % (_ms(cold["first_ever_startup_ms"]), _ms(cold["startup_p50_ms"]), _ms(cold["startup_max_ms"])),
            "- Start to first text: median %s ms; slowest %s ms. Most memory held: %s MB." % (_ms(cold["first_text_p50_ms"]), _ms(cold["first_text_max_ms"]), _num(cold["peak_rss_mb"])),
            "",
        ]
    else:
        out += ["Cold starts: unknown (not run).", ""]
    for run in summary["warm_runs"]:
        out.append(
            "- Warm run %s: wall %s ms, ready after %s ms (load %s ms), processor %s s, most memory %s MB, exit %s%s%s."
            % (
                run["lang"],
                _ms(run["wall_ms"]),
                _ms(run["startup_ms"]),
                _ms(run["load_ms"]),
                _num(run["cpu_s"]),
                _num(run["peak_rss_mb"]),
                run["exit_code"] if run["exit_code"] is not None else UNKNOWN,
                ", TIMED OUT" if run["timed_out"] else "",
                ", unavailable: %s" % run["unavailable"] if run["unavailable"] else "",
            )
        )
    out.append("")
    return out
