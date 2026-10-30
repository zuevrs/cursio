# The runner on the Mac mini

This page is for the owner of the repository. It says what the runner on the Mac mini is, what it can reach, why that is fine while the repository is private, and what to do **before the repository is made public** (step B8 of the opening).

## What it is

GitHub runs the jobs of the workflows `CI` and `Release` on a machine. By default that is one of GitHub's own. This repository can send them to our own Mac mini instead. A small program from GitHub, the *Actions runner*, lives on the Mac mini, asks GitHub for work and runs one job at a time. It has the label `cursio-mini`. `release/runner/runner_mini.sh` installs it: the version is pinned in the script, the download is checked against a pinned sum and refused if it differs, and the runner is started by ONE LaunchAgent (it starts at login, starts again if it stops, and runs at a low priority: nice 10, in the background).

One repository variable decides where the jobs run, `CI_RUNS_ON`:

- not set: GitHub's own machines, exactly as before;
- `["self-hosted","cursio-mini"]`: the Mac mini, for every job of `ci.yml` and `release.yml`.

To go back, delete the variable (`gh variable delete CI_RUNS_ON`). The runner can stay installed and idle.

The jobs take turns on the Mac. A job first runs `release/runner/wait_quiet.sh`: while a measurement has marked the Mac quiet it waits (90 minutes at most, then it fails with a plain line saying so), and it takes ONE lock, so two jobs never overlap. The lock is let go at the end of the job, also when the job fails or is cancelled. A lock left by a job that died is taken over: at once when that job's process is gone, after three hours at the latest.

## Where the dmg is built, and what the owner does

On the Mac mini, by this runner, when `CI_RUNS_ON` names it; otherwise on a GitHub Mac. The dmg from the Mac mini is **unsigned**: the run never signs and never notarizes, whatever secrets exist (`release.yml` turns signing off whenever the variable is set). The same run makes `SHA256SUMS` and the `.sha256` file of the dmg, and leaves a DRAFT release with the five files, as `docs/RELEASE.md` says. Publishing stays the owner's: in the draft, untick `Set as a pre-release` and tick `Set as the latest release`, then press the green button. Nothing on this page changes the steps of `docs/RELEASE.md`.

## What the runner can reach

A job is whatever the workflow files say, and it runs as the user of the Mac mini who owns the runner. So a job can read what that user can: the home folder, its keys and tokens, the network of the house, every other program on the machine. It also gets the run's own `GITHUB_TOKEN`: read-only in `CI`, and only the job that makes the draft release may write, with no other secret. `ci.yml` names no secret at all.

On the Mac mini the script puts three things, and nothing else: the runner's folder `~/actions-runner` (with the work folder `_work` inside), the LaunchAgent file `~/Library/LaunchAgents/dev.cursio.actions-runner.plist`, and its log `~/Library/Logs/cursio-actions-runner.log`. The Rust toolchain and the other tools are the Mac's own and are never touched by `install` or `remove`.

## Why that is fine for a private repository

Only people with write access can push a branch or open a pull request in a private repository, and a workflow is run from the branch it is on. Those are the people who can already read all of the code and who are trusted with the Mac. Two rules hold even so, and `src/workflow_tests.rs` keeps them:

- a pull request from a fork never runs on the runner: when the variable sends a job to the Mac mini, its `if:` lets a pull request through only when `github.event.pull_request.head.repo.full_name == github.repository`;
- no workflow uses `pull_request_target`: it runs the base branch's file with its token and secrets for somebody else's pull request.

## Before the repository is public (B8)

A public repository takes pull requests from anyone, and the workflow file inside a pull request is that stranger's own: on a self-hosted runner their commands would run as the owner, on the Mac mini. So before the repository becomes public, do ONE of these two things, and write down in step B8 which one.

1. **Take the runner away.** This is the safe way. On the Mac mini make a remove token and run the script with it on standard input:

   ```sh
   gh api -X POST repos/OWNER/REPO/actions/runners/remove-token --jq .token | bash release/runner/runner_mini.sh remove
   gh variable delete CI_RUNS_ON --repo OWNER/REPO
   ```

   Everything goes back to GitHub's own machines, which a public repository uses free of charge. (`runner_mini.sh remove --local-only` deletes the runner from the Mac mini with no token; then delete it from the repository's Settings, Actions, Runners.)
2. **Or keep it, and set all three of these first.**
   - Settings, Actions, General, Fork pull request workflows: choose **Require approval for all outside collaborators** (in a private repository: leave **Run workflows from fork pull requests** off).
   - Settings, Actions, General, Workflow permissions: **Read repository contents and packages permissions**.
   - The runner is limited to this repository. It is registered for ONE repository (`install --url https://github.com/OWNER/REPO`), so no other repository can use it. If it was registered for an organisation instead, limit the runner group to **Selected repositories** with this one (the organisation's Settings, Actions, Runner groups).

   Even then, every approval is a click that lets a stranger's commands run on the Mac mini: read the whole pull request, its workflow files too, before you click.

## Day to day

```sh
bash release/runner/runner_mini.sh status        # is it alive, which version, when did the last job run
bash release/runner/runner_mini.sh stop          # unload it; refuses while a job runs unless --now
bash release/runner/runner_mini.sh start         # load it again
bash release/runner/wait_quiet.sh status         # is the Mac marked quiet, and who holds the lock
```

Every word of `runner_mini.sh` takes `--dry-run`, which says what it would do and changes nothing. The first install, on the Mac mini, with the token on standard input (it is shown nowhere and written nowhere):

```sh
gh api -X POST repos/OWNER/REPO/actions/runners/registration-token --jq .token | bash release/runner/runner_mini.sh install --url https://github.com/OWNER/REPO
gh variable set CI_RUNS_ON --repo OWNER/REPO --body '["self-hosted","cursio-mini"]'
```

The two scripts have self-tests that touch nothing real (stand-ins for the runner, launchd and the network, in a scratch home folder): `bash release/runner/test_runner_mini.sh` and `bash release/runner/test_wait_quiet.sh`.
