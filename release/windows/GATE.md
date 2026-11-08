# Putting the Windows check into the gate and the round

For the orchestrator. The worker that wrote this (build114) may not edit `.par/tools/`, so nothing here is applied: these are the exact lines, and what to set on GitHub once the owner agrees. Nothing was pushed and no variable was set.

The check is `release/windows/check.sh headless` (the session server and every verb, compiled for `x86_64-pc-windows-msvc`, about 3 minutes in a cold folder on a loaded Mac) and `release/windows/ratchet.sh headless` (it fails only when the number GREW against `.github/windows-errors.txt`, or when the check did not end, or when cargo failed with no counted error). On the base commit the three numbers were 404, 424 and 843. Since fix181 the third is no longer errors: the test code builds for Windows with none and is held at 0, and the third number is how many tests are ignored on Windows (`ratchet.sh` counts the lines `ignore = "` in `src` itself), which only goes down. [README.md](README.md) says what the shapes are and why the window ones need two stand-ins.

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

- By hand, where CI cannot be reached (the line goes beside `par gate WORKTREE --full --only h` and `cargo deny` in the standing check before a push): `CARGO_TARGET_DIR=/a/folder/of/your/own release/windows/check.sh headless; CARGO_TARGET_DIR=/the/same/folder release/windows/ratchet.sh headless`. The ratchet's exit status is the verdict; the check's is 101 while the headless or the window shape has an error (the file's first two numbers are `0` when it has none).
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
| `WINDOWS_TESTS` | `true` | Also runs `cargo test --no-default-features` there, with an empty settings file. The tests that need a Unix are `#[cfg(unix)]` and the ones that fail on Windows for a cause of the program or of the test are ignored with their reason (the third number of the file counts them), so the test code compiles there and a red run is news. |

The order for the small PC: register its runner, set `CI_WINDOWS_RUNS_ON`, watch the job count and not block, then `WINDOWS_BLOCKING=true`, later `WINDOWS_CLIPPY=true`, last `WINDOWS_TESTS=true`. A fork's pull request reaches none of the machines of ours: both jobs carry the fork guard that `src/workflow_tests.rs` pins.

### `WINDOWS_TESTS`: not set, and the numbers it rests on (fix181)

A worker of the PC cannot set it: the PC has the model's route and nothing else (no network for `gh`, no login), so the line is left for the owner, and nothing was set:

```sh
gh variable set WINDOWS_TESTS --repo OWNER/REPO --body true     # read with: gh variable list; undo with: gh variable delete WINDOWS_TESTS
```

What it switches on is the step `Tests, no window` of the job `windows` in `.github/workflows/windows.yml` (`cargo test --locked --release --no-default-features`, one process for the whole crate, an empty settings file), and that job does not run until `CI_WINDOWS_RUNS_ON` names a machine. The Mac gate reads no such variable: its Windows step is `check.sh headless` and `ratchet.sh`, which now also fail when the number of ignored tests grew.

The last run (headless test program, on the PC, in batches of about 250 tests, the 29 that a batch ran out of time on by name, `RUST_MIN_STACK=67108864`, a home of its own under `C:\cp`): **7,180 tests, 6,992 passed, 185 ignored, 3 failed.** The 185 are 182 with their cause in words (`#[cfg_attr(windows, ignore = "...")]`, counted by the third number of `.github/windows-errors.txt`, 210 with the 28 lines of `ignore = "` that were there before and ignore a test on every OS for a reason of their own) and 3 that were ignored before and are built in this shape. 63 lines of `#[cfg(unix)]` take 66 more tests out of the Windows build (7,243 before). Two of the 3 that failed are red on every OS, because they read the text of `src`: `dead_rules::no_new_dead_code_allows` (`src/os_fonts.rs:22` and `:27`, `src/keymap/windows.rs:34` have `#[allow(dead_code)]` with no reason) and `words_test::the_window_says_project_task_worktree_thread_automation_and_session` (`src/workspace/actions.rs:327` says "Could not"). Mend those two, or the step is red from its first run. The third is `checkpoint::tests::a_warm_turn_of_five_thousand_files_in_a_shadow_store_takes_under_one_second` (`src/checkpoint/tests.rs:1471`): a budget of one second for a warm turn, which the PC missed in that run (7 s, the cold start 25 s, while other builds ran on it) and met in the two runs before.

What the numbers do not say: the PC ran batches and never the whole crate in one process, as the step does; and tests that put many threads on one file do not end the same way on every run (`accounts::tests::concurrent_store_mutations_preserve_all_updates_under_flock` and `plugins::files_tests::two_cursios_that_put_the_extension_in_at_once_both_find_it_there` passed on one run and failed on the next, so they are ignored; `gitops::overlap_tests::files_that_git_does_not_know_yet_count_and_a_change_that_is_the_same_in_both_does_not` failed once in a loaded batch and passed alone 7 times). The Linux job gives its test step `release/runner/retest_alone.sh`; the Windows step does not have it yet.
