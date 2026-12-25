"""Run the bundle script with a stand-in compiler and the two locked crate archives."""
import json
import os
from pathlib import Path
import sys
import build
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]

# Stop before packaging. Assert that Cargo would receive both verified sources.
COMPILER = r'''#!/usr/bin/env python3
import json
import os
from pathlib import Path
import sys
args = sys.argv[1:]
with Path(os.environ["CALLS"]).open("a") as calls:
    print(json.dumps(args), file=calls)
if args[0] == "metadata":
    if "SOURCE" not in os.environ:
        sys.exit(1)
    print(Path(os.environ["SOURCE"]).read_text())
    sys.exit(0)
assert "kit-styles" in args
config = args[args.index("--config") + 1]
config = Path(config).read_text(encoding="utf-8")
assert config.startswith("paths=")
kit, markdown = map(Path, json.loads(config[6:]))
assert "pub fn set_hidden_ranges" in (kit / "src/input/editor/decorations.rs").read_text()
assert "tokenizer.events[end].name == Name::ListItem" in (markdown / "src/construct/list_item.rs").read_text()
sys.exit(47)
'''


class StyledBundle(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="styled bundle ")
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.calls = self.root / "calls"
        self.app = self.root / "target/Cursio.app"
        cargo_home = self.root / "build cache"
        local = cargo_home / "registry/cache/local"
        local.mkdir(parents=True)
        cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
        for name in ("gpui-base-0.8.1.crate", "markdown-1.0.0.crate"):
            shutil.copyfile(next(cache.glob("*/" + name)), local / name)
        self.env = dict(PATH=str(self.root) + os.pathsep + os.environ["PATH"], HOME=str(self.root),
                        CARGO_HOME=str(cargo_home),
                        CARGO_TARGET_DIR=str(self.root / "target"), CALLS=str(self.calls),
                        CURSIO_LINK_SDK="0", TMPDIR=str(self.root))
        for tool, code in {"cargo": COMPILER, "xcrun": "#!/bin/sh\nexit 1\n",
                           "codesign": '#!/bin/sh\necho signed >> "$CALLS"\nexit 1\n'}.items():
            (self.root / tool).write_text(code)
            (self.root / tool).chmod(0o755)

    def bundle(self, **overrides):
        return subprocess.run(["sh", "bundle.sh"], cwd=ROOT, env={**self.env, **overrides},
                              capture_output=True, text=True)

    def test_developer_check_uses_the_same_renderer(self):
        result = subprocess.run([sys.executable, "-B", "tools/textarea/build.py", "check", "--features", "offscreen"],
                                cwd=ROOT, env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 47, result.stderr)
        args = json.loads(self.calls.read_text())
        self.assertEqual(args[:6], ["check", "--locked", "--release", "--features", "kit-styles", "--config"])
        self.assertEqual(args[7:], ["--features", "offscreen"])
        self.assertFalse(self.app.exists())

    def test_linked_override_directory_is_refused_before_build(self):
        target = self.app.parent
        target.mkdir()
        (target / "cursio-textarea").symlink_to(self.root, target_is_directory=True)
        self.assertNotEqual(self.bundle().returncode, 0)
        self.assertFalse(self.calls.exists())

    def test_bad_crate_never_falls_back_to_an_unstyled_build(self):
        cache = self.root / "cargo-home/registry/cache/local"
        cache.mkdir(parents=True)
        (cache / "gpui-base-0.8.1.crate").write_bytes(b"not the locked version")
        result = self.bundle(CARGO_HOME=str(self.root / "cargo-home"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("No verified gpui-base", result.stderr)
        self.assertFalse(self.calls.exists())
        self.assertFalse(self.app.exists())

    def test_ordinary_bundle_and_release_build_the_same_renderer(self):
        for repo, root in (("", "CARGO_TARGET_DIR"), ("example/app", "CARGO_HOME")):
            result = self.bundle(CURSIO_RELEASE_REPO=repo)
            self.assertEqual(result.returncode, 47, result.stderr)
            args = json.loads(self.calls.read_text().splitlines()[-1])
            self.assertEqual(args[:-1], ["build", "--release", "--locked", "--features", "native-browser",
                                         "--features", "kit-styles", "--config"])
            path = Path(args[-1])
            self.assertIn(Path(self.env[root]).resolve(), path.parents)
            when = path.stat().st_mtime_ns
            result = self.bundle(CURSIO_RELEASE_REPO=repo, CURSIO_NATIVE_BROWSER="0")
            self.assertEqual(result.returncode, 47, result.stderr)
            args = json.loads(self.calls.read_text().splitlines()[-1])
            self.assertNotIn("native-browser", args)
            self.assertEqual(Path(args[-1]), path)
            self.assertEqual(path.stat().st_mtime_ns, when)
            path.write_text("changed")
            self.assertNotEqual(self.bundle(CURSIO_RELEASE_REPO=repo).returncode, 47)
            self.assertEqual(path.read_text(), "changed")

    def test_first_bundle_resolves_locked_sources(self):
        result = self.bundle(CARGO_HOME=str(self.root / "empty"))
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(json.loads(self.calls.read_text()), ["metadata", "--locked", "--format-version", "1"])


    def test_offline_directory_sources_are_verified_before_patching(self):
        packages = []
        source = self.root / "source"
        for name, version, checksum in build.PATCHES:
            crate = name + "-" + version
            build.unpack(source, crate, build.cached_crate(Path(self.env["CARGO_HOME"]), name, version, checksum))
            (source / crate / ".cargo-checksum.json").write_text("{}")
            packages.append(dict(name=name, version=version, source="registry+local",
                                 manifest_path=str(source / crate / "Cargo.toml")))
        metadata = self.root / "fixtures.json"
        metadata.write_text(json.dumps(dict(packages=packages)))
        options = dict(CARGO_HOME=str(self.root / "offline"), SOURCE=str(metadata))
        before = build.digest(source)
        result = self.bundle(**options)
        self.assertEqual(result.returncode, 47, result.stderr)
        self.assertEqual(build.digest(source), before)
        (source / "markdown-1.0.0/src/lib.rs").write_text("replaced")
        self.assertIn("Unverified contents", self.bundle(**options).stderr)


if __name__ == "__main__":
    unittest.main()
