#!/usr/bin/env python3
"""Writes the licence texts of other people's software that a binary release has to carry.

For every Rust crate that the Mac app is built from, it writes the name, the version, the licence named in the package, where the
package lives and the text of the licence files that the package itself carries (LICENSE*, COPYING*, NOTICE*), read from cargo's
own source folder. It runs after `cargo build --locked` has fetched the crates, and asks for the network only for a crate that the
build did not need (one for another system), when it is online. Then it adds the licence of the icons of the interface (`assets/icons`,
with the table that says which file is the set's and which is drawn for Cursio), the notice of the logos that are drawn in the app
(`assets/logos`) and the notice of the font that is in it (`assets/fonts`, with the full text of the licences that the icon sets of the
font bring besides MIT, read from NOTICES.md), which are not crates.

    python3 release/gen_notices.py [--target aarch64-apple-darwin] [--out target/THIRD-PARTY-LICENSES.txt]

What goes in is the crates that cargo would build for the target, build tools and macros included, and not what is only used by
tests. That is a few more than are linked into the program, never fewer. The file is the same on every run for one Cargo.lock.

A crate whose package has no licence file, and whose licence has a fixed text (MIT, Apache-2.0, BSD-3-Clause, BSD-2-Clause, ISC,
Zlib, Unlicense, CC0-1.0, BSL-1.0; the texts are in release/licence_texts), gets that standard text under a heading that says so,
with the authors its Cargo.toml names as the copyright line (an e-mail address is left out; with no authors the line says "The
authors of the crate NAME"; no name and no year is ever made up). An `OR` expression takes the first of those in the order above.
The line `authors named in the package`, which every crate's section has, gives the names only for the same reason: no e-mail address of
an author is anywhere in the file.

It is not a legal check: `cargo deny check licenses` is that. A crate that has no licence file and whose licence is another one
(MPL-2.0 and the like, or an `AND` / `WITH` expression) keeps a line that says so and is listed at the end, for a person to look at.
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)([-_.].*)?$", re.I)
RULE = "=" * 78
TEXTS = Path(__file__).resolve().parent / "licence_texts"
# The licences that have a fixed text, in the order in which an `OR` expression takes its first one.
STANDARD = ["MIT", "Apache-2.0", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Zlib", "Unlicense", "CC0-1.0", "BSL-1.0"]
# A dedication to the public domain has no holder: no copyright line is put over it.
NO_HOLDER = {"Unlicense", "CC0-1.0"}
NO_FILE_HEADING = ("The crate ships no licence file. This is the standard text of the licence it names, with the authors its "
                   "Cargo.toml names.")


def standard_licence(expr):
    """The standard licence to give for a licence expression of a package, or None when it is not one that has a fixed text.

    `A OR B` and the older `A/B` take the first of STANDARD that occurs; `AND`, `WITH` and brackets are not simple enough to choose from."""
    if not expr or re.search(r"\b(AND|WITH)\b|[()]", expr, re.I):
        return None
    names = {n.strip().lower() for n in re.split(r"\s+OR\s+|/", expr, flags=re.I) if n.strip()}
    return next((s for s in STANDARD if s.lower() in names), None)


def author_names(pkg):
    """The names in the `authors` of the package. An e-mail address is a person's own, not part of a notice, so `Name <address>` gives
    `Name` and an address with no angle brackets round it goes too; an author that is only an address gives no name, and none is made up."""
    names = []
    for a in pkg.get("authors") or []:
        n = re.sub(r"\s+", " ", re.sub(r"\S+@\S+", "", re.sub(r"<[^>]*>", "", a))).strip()
        if n:
            names.append(n)
    return names


def copyright_line(pkg):
    """`Copyright (c) NAMES` from the `authors` of the package, an e-mail dropped (`author_names`); no name is made up."""
    names = author_names(pkg)
    if not names:
        return f"Copyright (c) The authors of the crate {pkg['name']}"
    # A name with a comma in it ("Doe, Jane") would be read as two names if the names were joined by commas.
    return "Copyright (c) " + ("; " if any("," in n for n in names) else ", ").join(names)


def standard_text(pkg, licence):
    """The lines of the section for a crate that ships no licence file: the heading, then the standard text of `licence`."""
    out = [NO_FILE_HEADING, f"(the licence is {licence}, chosen from: {pkg.get('license')})", "", f"--- {licence} (standard text)"]
    if licence not in NO_HOLDER:
        out += [copyright_line(pkg), ""]
    out += [(TEXTS / f"{licence}.txt").read_text(encoding="utf-8").strip(), ""]
    return out


def reachable(meta):
    """The ids of the packages that the root one needs, leaving out those that only a test or an example needs."""
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    seen, stack = set(), [meta["resolve"]["root"]]
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            if {k.get("kind") for k in dep["dep_kinds"]} == {"dev"}:
                continue
            stack.append(dep["pkg"])
    return seen


# What the words of the second column of assets/icons/SOURCES.tsv mean, said once over the table, for the person who reads the licence: it is the
# licence of the set (Hugeicons), and the one kind of file that is not the set's is the one drawn by hand for Cursio (NOTICES.md says the same).
ICON_ORIGINS = ("SOURCES.tsv says for each file where it comes from: `free` is a picture of the set itself (`free+fill`: with a fill added), "
                "`monocode` is the copy of the set that MonoCode ships (MIT licence), and `hand` is a picture drawn for Cursio on the same grid, "
                "which is Cursio's own and is under the licence of its code (MIT or Apache-2.0). The licence above is the set's.")


def icons(root):
    """The licence of the icons of the interface (assets/icons) and the table that says whom it is for, as lines; none when the folder is not there.

    The folder has no NOTICE, as the logos and the font have: its LICENSE is the set's (Hugeicons, MIT) and SOURCES.tsv says for each file whether it
    is the set's own, a copy of it or drawn for Cursio. Both are given as they are, a licence is copied and never reworded, so that no release
    carries the icons with no text of theirs (b898: the notice was written for the logos and the font only, and r186's icons went out with none)."""
    folder = root / "assets" / "icons"
    lines = []
    if (folder / "LICENSE").is_file():
        lines += ["--- assets/icons/LICENSE", (folder / "LICENSE").read_text(errors="replace").strip(), ""]
    if (folder / "SOURCES.tsv").is_file():
        lines += [ICON_ORIGINS, "", "--- assets/icons/SOURCES.tsv", (folder / "SOURCES.tsv").read_text(errors="replace").strip(), ""]
    if not lines:
        return []
    return [RULE, "The icons of the interface that the app draws (assets/icons: the free set of Hugeicons), under the licence named here", ""] + lines


def logos(root):
    """The notice and the licence of the logos, as lines; none when the folder is not there."""
    folder = root / "assets" / "logos"
    lines = []
    for name in ("NOTICE", "LICENSE"):
        f = folder / name
        if f.is_file():
            lines += [f"--- assets/logos/{name}", f.read_text(errors="replace").strip(), ""]
    if not lines:
        return []
    return [RULE, "The logos of other programs that the app draws (assets/logos), under the licences named here", ""] + lines


# The section of NOTICES.md that holds, whole, the licence texts that the icon sets of the font bring besides the MIT licence of the Nerd Fonts
# project (src/docs_tests/licence_tests.rs pins each text there by its length and a checksum). The app and the release carry only this file and
# not NOTICES.md, so the same lines are read from there and put in below: one text, kept in one place, that the repository and the app cannot
# disagree about.
ICON_SET_LICENCES = "## The licence texts of the icon sets in the font"


def icon_set_licences(root):
    """The licence texts of the icon sets of the font, as lines, read from the section of NOTICES.md that holds them; none when the file or
    the section is not there.

    Each text is the block in a ```text fence under a `### NAME` heading of that section. It is given as `--- NAME` and then its lines as they
    are: a licence is copied, never reworded, and the fence of the page is not part of it."""
    notices = root / "NOTICES.md"
    if not notices.is_file():
        return []
    page = notices.read_text(errors="replace").splitlines()
    if ICON_SET_LICENCES not in page:
        return []
    start = page.index(ICON_SET_LICENCES) + 1
    end = next((i for i in range(start, len(page)) if page[i].startswith("## ")), len(page))
    out = []
    for at in range(start, end):
        if not page[at].startswith("### "):
            continue
        # This text ends where the next heading of its level, or the end of the section, begins.
        stop = next((i for i in range(at + 1, end) if page[i].startswith("### ")), end)
        opens = next((i for i in range(at + 1, stop) if page[i] == "```text"), None)
        closes = next((i for i in range(opens + 1, stop) if page[i] == "```"), None) if opens is not None else None
        if closes is not None:
            out += [f"--- {page[at][4:].strip()}", *page[opens + 1:closes], ""]
    return out


def fonts(root):
    """The notice and the licence of the font that is in the app (assets/fonts), and the texts of the licences that its icon sets bring, as
    lines; none when the folder is not there."""
    folder = root / "assets" / "fonts"
    lines = []
    for name in ("NOTICE", "LICENSE"):
        f = folder / name
        if f.is_file():
            lines += [f"--- assets/fonts/{name}", f.read_text(errors="replace").strip(), ""]
    if not lines:
        return []
    texts = icon_set_licences(root)
    if texts:
        lines += ["The glyphs of the font come from icon sets of other people. The licences they bring besides MIT ask that their text goes",
                  "with the font, so each one is given here in full (the same text as the end of NOTICES.md):", ""] + texts
    return [RULE, "The font that the app carries (assets/fonts: symbols only), under the licences named here", ""] + lines


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--target", default="aarch64-apple-darwin")
    ap.add_argument("--root", default=str(ROOT), help="the repository (default: the folder above release/)")
    ap.add_argument("--out", default=None, help="default: target/THIRD-PARTY-LICENSES.txt under the repository")
    a = ap.parse_args()
    root = Path(a.root)
    a.out = a.out or str(root / "target" / "THIRD-PARTY-LICENSES.txt")
    # Offline first: when the crates are in cargo's folder (after a build, or on a computer that has built before) nothing is fetched. A
    # fresh runner has fetched only what its own build needed, and then cargo may fetch the rest, for it is online.
    for network in (["--offline"], []):
        r = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", *network, "--filter-platform", a.target],
                           cwd=root, capture_output=True, text=True)
        if not r.returncode:
            break
    if r.returncode:
        sys.exit(f"gen_notices: cargo metadata failed: {r.stderr[-300:]}")
    meta = json.loads(r.stdout)
    keep = reachable(meta)
    pk = {p["id"]: p for p in meta["packages"]}
    crates = sorted((pk[i] for i in keep if pk[i]["name"] != "cursio"), key=lambda p: (p["name"], p["version"]))

    head = [f"Software of other people in Cursio: {len(crates)} Rust crates (for {a.target}), and the icons, the logos and the font at the end, each under the",
            "licence named here. Cursio itself is under MIT or Apache-2.0, at your option (NOTICES.md).", "", "The crates:"]
    head += [f"  {p['name']} {p['version']}  --  {p.get('license') or 'see its file'}" for p in crates]
    out, without, given = [], [], []
    for p in crates:
        folder = Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and LICENSE_FILE.match(f.name)) if folder.is_dir() else []
        out.append(RULE)
        out.append(f"{p['name']} {p['version']}  --  {p.get('license') or 'see the file'}")
        if p.get("repository"):
            out.append(p["repository"])
        # The names only, as the copyright line has them: an address that a person put in a Cargo.toml is not copied into every download.
        if author_names(p):
            out.append("authors named in the package: " + "; ".join(author_names(p)))
        out.append("")
        if not files:
            licence = standard_licence(p.get("license"))
            if licence:
                given.append(f"{p['name']} {p['version']} ({licence})")
                out += standard_text(p, licence)
                continue
            without.append(f"{p['name']} {p['version']} ({p.get('license')})")
            out.append("(this package carries no licence file; the licence is the one named above)\n")
            continue
        for f in files:
            out.append(f"--- {f.name}")
            out.append(f.read_text(errors="replace").strip())
            out.append("")
    out += icons(root)
    out += logos(root)
    out += fonts(root)
    if given:
        out.append(RULE)
        out.append(f"{len(given)} crates whose package has no licence file, with the standard text of the licence they name (above):")
        out.extend("  " + g for g in given)
    if without:
        out.append(RULE)
        out.append(f"{len(without)} crates whose package has no licence file and whose licence has no standard text here:")
        out.extend("  " + w for w in without)
    Path(a.out).parent.mkdir(parents=True, exist_ok=True)
    Path(a.out).write_text("\n".join(head + [""] + out) + "\n")
    size = Path(a.out).stat().st_size
    print(f"gen_notices: {len(crates)} crates, {len(given)} without a licence file given the standard text, "
          f"{len(without)} without one and left for a person, {size // 1024} KiB -> {a.out}")


if __name__ == "__main__":
    main()
