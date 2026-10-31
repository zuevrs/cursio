# Putting the Windows check into the gate and the round

For the orchestrator. The worker that wrote this (build114) may not edit `.par/tools/`, so nothing here is applied: these are the exact lines, and what to set on GitHub once the owner agrees. Nothing was pushed and no variable was set.

The check is `release/windows/check.sh headless` (the session server and every verb, compiled for `x86_64-pc-windows-msvc`, about 3 minutes in a cold folder on a loaded Mac) and `release/windows/ratchet.sh headless` (it fails only when the number GREW against `.github/windows-errors.txt`, or when the check did not end, or when cargo failed with no counted error). On the base commit the three numbers are 404, 424 and 843, and `windows-errors.txt` holds them, so the ratchet passes today. [README.md](README.md) says what the shapes are and why the window ones need two stand-ins.

## 1. The merge gate: one step in track `h` of `.par/tools/pm`

`par gate WORKTREE --full --only h` then runs the Windows check after the Linux cross clippy, and `par round` runs it with every full gate, on the tip of the merge worktree, which is the very commit that is later pushed. Apply this patch (it is the whole change; `ast.parse` reads the patched file, and the new step's command was run as written in the worker's folder):

```diff
--- a/.par/tools/pm
+++ b/.par/tools/pm
@@ -483,7 +483,8 @@
     if want_full:
         tracks["h"][1].extend([("clippy", "clippy", ["--no-default-features"] + clip + deny),
                                ("test", "test", ["--no-default-features"]),
-                               ("linux clippy", "clippy", ["--no-default-features", "--target", "x86_64-unknown-linux-gnu"] + clip + deny)])
+                               ("linux clippy", "clippy", ["--no-default-features", "--target", "x86_64-unknown-linux-gnu"] + clip + deny),
+                               ("windows", "windows", [])])  # build114: the compile check for Windows and its ratchet (release/windows/GATE.md)
     if want_full or (only_set and "d" in only_set):
         tracks["d"] = ("target-default", [("test", "test", []), ("clippy", "clippy", clip + deny)])
     if want_full or (only_set and "g" in only_set):
@@ -531,6 +532,10 @@
                     golden_tool = PAR / "tools" / "golden"
                 bin_path = wt / tdir / "release" / "cursio"
                 argv = [str(golden_tool), "check", str(bin_path), "--out", str(logdir / "golden"), "--if-reachable"]
+            elif verb == "windows":
+                # build114 (release/windows/GATE.md): release/windows/check.sh exits 101 while the tree has errors for Windows, which is no news; the ratchet
+                # decides: it fails when a number GREW against .github/windows-errors.txt, or when the check did not end, or failed with no counted error.
+                argv = ["bash", "-c", "release/windows/check.sh headless > /dev/null; release/windows/ratchet.sh headless"]
             else:
                 argv = ["cargo", verb, "--locked", "--release"] + extra
                 if fast_profile(verb):
@@ -541,6 +546,8 @@
                 if verb == "test" and not os.environ.get("PM_GATE_PTY"):
                     argv = no_pty(argv)
             step_env = {**env, "RUST_MIN_STACK": FAST_STACK} if verb == "test" and fast_profile("test") else env
+            if verb == "windows":
+                step_env = {**step_env, "CARGO_TARGET_DIR": str(wt / "target-windows")}  # a folder of its own: a Windows target spoils the cache of the headless one
             tmp = run_tmp() if verb == "test" else None  # fix116 b188: a TMPDIR of its own for the step (compile, shards and reruns), taken away when it is over
             if tmp:
                 step_env = {**step_env, "TMPDIR": tmp}
```

The step shows as `h: windows` in the log, so `par gate --steps "h: windows"` runs it alone. The gate's machine needs the Windows standard library in its toolchain (`rustup target add x86_64-pc-windows-msvc`, once; the script stops with that line when it is missing). To make it start warm, add `"target-windows"` to the tuple `("target-default", "target-headless")` of the line `for extra in ...` in `cmd_merge`, and keep that folder as the seed does for the others (optional: the cold cost is the 3 minutes above).

## 2. The push, and CI

- By hand, where CI cannot be reached (the line goes beside `par gate WORKTREE --full --only h` and `cargo deny` in the standing check before a push): `CARGO_TARGET_DIR=/a/folder/of/your/own release/windows/check.sh headless; CARGO_TARGET_DIR=/the/same/folder release/windows/ratchet.sh headless`. The ratchet's exit status is the verdict; the check's is 101 until the file says `0 0 0`.
- On GitHub nothing needs to change in `.par/tools/ci_branch`: the draft pull request it opens runs `.github/workflows/windows.yml` too, `gh pr checks` lists its job `Windows (compile check, from this machine)` beside `Linux` and `Dependencies`, and `--wait` fails the branch when that job is red. Its closing line says "the Linux job and the dependencies check": add "and the Windows check" if the wording matters. On the one runner of the mini the job queues behind the others and costs the mini a few minutes more per push (cold, on a loaded Mac, the three shapes took 3, 1 and 8 minutes; the folder stays warm on the runner).

## 3. Lowering the file

A number that fell is told by the ratchet (`lower the file to N`) and never fails. With several workers in the Windows wave, each lowering the one line of `.github/windows-errors.txt` in its own branch gives a conflict at every merge; the way that avoids it is that workers do not edit the file and the round lowers it ONCE, after a landing, to the numbers of the merged tip (run `check.sh` for the three shapes there, then `ratchet.sh`, and write the line it prints as `would read:`). Until it is lowered, a gain is not yet held, so it is best lowered before the next pack of the wave is merged.

## 4. The repository variables

Set with `gh variable set NAME --repo OWNER/REPO --body VALUE` (as `release/RUNNER.md` does for `CI_RUNS_ON`), read with `gh variable list`, and undone with `gh variable delete NAME`. None of them needs a commit.

| Variable | Value | What it does |
| --- | --- | --- |
| `CI_RUNS_ON` | a JSON list of labels, for example `["self-hosted","cursio-mini"]` | Already there for `ci.yml`. `windows.yml` reads it too: the job `windows_check` runs on that machine, and with the variable unset on GitHub's Ubuntu. |
| `CI_WINDOWS_RUNS_ON` | a JSON list of labels, for example `["self-hosted","windows","cursio-pc"]` or `["windows-2025"]` | Not set today. The job `windows` (native Windows) does not run at all until this names a machine; it is skipped, which `ci_branch` takes as passed. Set it only when that machine's runner is registered and online, or the job waits for a runner that is not there. It never reads `CI_RUNS_ON`, so the Mac is never sent a Windows job. |
| `WINDOWS_BLOCKING` | `true` | Not set today. While not `true`, a red `windows` job counts and does not fail the pull request (`continue-on-error`). Set it when the tree is green on the real machine. |
| `WINDOWS_CLIPPY` | `true` | Also runs clippy (`--all-targets --no-default-features -- -D warnings`) in the job `windows`. |
| `WINDOWS_TESTS` | `true` | Also runs `cargo test --no-default-features` there, with an empty settings file. Only after the tests that need a Unix are marked `#[cfg(unix)]` (the third number of the file is `0`): until then the test code does not compile on Windows. |

The order for the small PC: register its runner, set `CI_WINDOWS_RUNS_ON`, watch the job count and not block, then `WINDOWS_BLOCKING=true`, later `WINDOWS_CLIPPY=true`, last `WINDOWS_TESTS=true`. A fork's pull request reaches none of the machines of ours: both jobs carry the fork guard that `src/workflow_tests.rs` pins.
