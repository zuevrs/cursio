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

It is not a legal check: `cargo deny check licenses` is that. A crate whose package has no licence file is listed at the end with
the licence it names, for a person to look at.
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
    out, without = [], []
    for p in crates:
        folder = Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and LICENSE_FILE.match(f.name)) if folder.is_dir() else []
        out.append(RULE)
        out.append(f"{p['name']} {p['version']}  --  {p.get('license') or 'see the file'}")
        if p.get("repository"):
            out.append(p["repository"])
        if p.get("authors"):
            out.append("authors named in the package: " + "; ".join(p["authors"]))
        out.append("")
        if not files:
            without.append(f"{p['name']} {p['version']} ({p.get('license')})")
            out.append("(this package carries no licence file; the licence is the one named above)\n")
            continue
        for f in files:
            out.append(f"--- {f.name}")
            out.append(f.read_text(errors="replace").strip())
            out.append("")
    out += logos(root)
    if without:
        out.append(RULE)
        out.append(f"{len(without)} crates whose package has no licence file:")
        out.extend("  " + w for w in without)
    Path(a.out).parent.mkdir(parents=True, exist_ok=True)
    Path(a.out).write_text("\n".join(head + [""] + out) + "\n")
    size = Path(a.out).stat().st_size
    print(f"gen_notices: {len(crates)} crates, {len(without)} without a licence file, {size // 1024} KiB -> {a.out}")


main()
