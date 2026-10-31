#!/usr/bin/env python3
"""Writes the licence texts of other people's software that a binary release has to carry.

For every Rust crate that the Mac app is built from, it writes the name, the version, the licence named in the package, where the
package lives and the text of the licence files that the package itself carries (LICENSE*, COPYING*, NOTICE*), read from cargo's
own source folder. It runs after `cargo build --locked` has fetched the crates, and asks for the network only for a crate that the
build did not need (one for another system), when it is online. Then it adds the notice of the logos that are drawn in the app
(`assets/logos`), which are not crates.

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


def fonts(root):
    """The notice and the licence of the font that is in the app (assets/fonts), as lines; none when the folder is not there."""
    folder = root / "assets" / "fonts"
    lines = []
    for name in ("NOTICE", "LICENSE"):
        f = folder / name
        if f.is_file():
            lines += [f"--- assets/fonts/{name}", f.read_text(errors="replace").strip(), ""]
    if not lines:
        return []
    return [RULE, "The font that the app carries (assets/fonts: symbols only), under the licence named here", ""] + lines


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

    head = [f"Software of other people in Cursio: {len(crates)} Rust crates (for {a.target}), and the logos at the end, each under the",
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
