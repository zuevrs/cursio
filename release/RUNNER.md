# The runner on the Mac mini

This page is for the owner of the repository. It says what the runner on the Mac mini is, what it can reach, why that is fine while the repository is private, and what to do **before the repository is made public** (step B8 of the opening).

## What it is

GitHub runs the jobs of the workflows `CI` and `Release` on a machine. By default that is one of GitHub's own. This repository can send them to our own Mac mini instead. A small program from GitHub, the *Actions runner*, lives on the Mac mini, asks GitHub for work and runs one job at a time. It has the label `cursio-mini`. `release/runner/runner_mini.sh` installs it: the version is pinned in the script, the download is checked against a pinned sum and refused if it differs, and the runner is started by ONE LaunchAgent (it starts at login, starts again if it stops, and runs at a low priority: nice 10, in the background).

One repository variable decides where the jobs run, `CI_RUNS_ON`:

- not set: GitHub's own machines, exactly as before;
- `["self-hosted","cursio-mini"]`: the Mac mini, for every job of `ci.yml` and `release.yml`.

To go back, delete the variable (`gh variable delete CI_RUNS_ON`). The runner can stay installed and idle.

The jobs take turns on the Mac, and they do not start on a Mac that is busy. A job first runs `release/runner/wait_quiet.sh`, and it waits (90 minutes at most in all, then it fails with a plain line saying so) while any of these is true: a measurement has marked the Mac quiet; the Mac is swapping (more than 75% of its swap is in use AND less than half of its memory is free now); less than 15 GB are free on its disk; or another job holds the ONE lock, so that two jobs never overlap. The lock is let go at the end of the job, also when the job fails or is cancelled. A lock left by a job that died is taken over: at once when that job's process is gone, after three hours at the latest. The next section gives the name of each number and says what else looks after the Mac.

## What keeps the Mac mini calm

The Mac mini has 16 GB of memory. It is also home to the owner's workers and to the checks of a merge round, and one compile of Cursio takes 8 to 11 GB. Two or three of them at once swap against each other and none ends. Four things keep that from a job of the runner, and keep the runner's job from adding to it. The first is in this repository. The others are programs of the owner's own folder `.par/tools/` on the Mac mini, which is not in this repository.

**1. The wait before a job starts** (`release/runner/wait_quiet.sh`). It looks at the quiet marker, then at the swap, then at the disk, and only then takes the lock. It says one line at once and one every 5 minutes while it waits. Each number is an environment variable of the step that runs the script; one that is not set has its usual value:

| Variable | Usual | What it is |
| --- | --- | --- |
| `PAR_QUIET_FILE` | `/private/tmp/cursio-par-quiet.json` | the marker that a round writes while its pictures and times are measured |
| `WAIT_QUIET_SWAP` | 75 | percent of the swap in use, over which (and with the memory short) a job waits; 0 means never look |
| `WAIT_QUIET_FREE` | 50 | percent of the memory free, under which the memory is short; 100 means the swap alone decides |
| `WAIT_QUIET_DISK_GB` | 15 | gigabytes free on the disk, under which a job waits; 0 means never look |
| `WAIT_QUIET_DISK_PATH` | `/System/Volumes/Data` | the volume that the disk is read from |
| `WAIT_QUIET_LOCK` | `/private/tmp/cursio-ci.lock` | the folder that is the one lock |
| `WAIT_QUIET_LIMIT` | 5400 | seconds a job waits before it fails (90 minutes) |
| `WAIT_QUIET_POLL`, `WAIT_QUIET_SAY`, `WAIT_QUIET_STALE` | 20, 300, 10800 | seconds between two looks, between two lines, and after which a lock is taken over |

A swap that is full of old pages on a Mac with free memory holds no job: only the swap AND a short memory together do. `bash release/runner/wait_quiet.sh status` says what stands now, and exits with 3 when a job would have to wait.

**2. The mini governor** (`.par/tools/mini_governor`). It lets the big compiles run one at a time. Of the `rustc` and `clippy-driver` programs that are older than 20 seconds and hold 3 GB or more, the oldest runs and the others are held: stopped, never ended, and let go when it is their turn. A hold ends by itself after 45 minutes at the latest. A test shard, a cargo, a build script, `cc` and `ld` are never touched. A compile of a job of the runner is held like any other, so the build step of a job can stand still for a while; the 150 minutes of the job count that time too, and nothing is lost. The governor is a launchd job of the user of the Mac mini, `dev.cursio.minigov`: `.par/tools/mini_setup.sh` puts `.par/tools/dev.cursio.minigov.plist` in `~/Library/LaunchAgents` and loads it, only when the file differs from the one in place. It starts at login, is started again 30 seconds after it stops, and stays away while the file `/tmp/mini_governor.off` exists.

| Lever | What it does |
| --- | --- |
| `touch /tmp/mini_governor.off` | stops the governor (it lets go of everything it holds first) and keeps launchd from starting it again; delete the file and it comes back |
| `python3 .par/tools/mini_governor --status` | reads only: whether it runs, and the big compiles it sees (running, held, under the line), each by name, gigabytes and age, never by command line |
| `python3 .par/tools/mini_governor --dry` | one look: who would run and who would be held; nothing is sent |
| `GOV_BIG_GB`, `GOV_MIN_AGE`, `GOV_KEEP`, `GOV_EVERY`, `GOV_MAX_HOLD_MIN`, `GOV_NAMES`, `GOV_HOURS`, `GOV_DIR` | the numbers of the rule, read from the environment when it starts: 3 GB, 20 seconds, 1 compile that runs, 8 seconds between looks, 45 minutes at most for a hold (0 means no cap), `rustc,clippy-driver`, 6 hours until it ends (the job says 0: no end), and `/tmp` for its log `mini_governor.log`, its off file, its lock and `mini_governor.held`, the list of what it holds. The job's own environment is the `EnvironmentVariables` of its plist |

**3. The swap guard of the queue** (`.par/tools/swap.py`). The owner's queue starts and resumes no worker on the Mac mini while the swap of the mini in use is over 75% AND the mini is under pressure now: less than half of its memory free, or its swapouts have grown by more than 2,048 pages since the reading before. A worker that runs is never stopped. It is the same rule as the swap wait of step 1.

| Lever | What it does |
| --- | --- |
| `python3 .par/tools/swap.py --mini` | one ssh, reads only: the swap, the free memory and the swapouts of the mini, and whether the queue holds starts there, and why |
| `.par/queue.mini_swap_off` or `PM_GATE_SWAP=0` | the queue does not look at the mini at all; nothing is asked over ssh (the variable turns the look of the gate's own shards off too) |
| `.par/queue.swap_off` | the same switch for the owner's own Mac: the queue holds nothing while the file is there |
| `.par/queue.mini_limit` | how many workers run on the mini at once: one number, read again while the queue runs |

**4. The pool of `mbx` and the tools that measure it.** The cargo of every worker goes through `mbx`, and its compile pool shares the memory of the mini: `mbx settings set scheduler.memory 11GiB` is the size of the pool, and `scheduler.reserve_cpus` and `scheduler.priority` stand beside it (`mbx settings ls` says all of them). Do not change them while a job or a measurement runs. `.par/tools/mini_measure` says which pair of `scheduler.memory` and `queue.mini_limit` finishes the same work soonest without swapping: it waits for a quiet mini before each try, sets `scheduler.memory` for that try and puts the old value back at the end (`--dry` says its plan and runs nothing). `.par/tools/mini_flood` only reads: which folders of the mini write the flood of files. Its answer helps to judge two settings of `mbx`, `cache_links` and `target.lanes`, and it changes neither. `.par/tools/mini_reap --census` says in one line what runs on the mini. `mini_reap --workers --do` ends what the workers that have ended left, and never touches the runner (`Runner.Worker`, anything under `actions-runner`).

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
bash release/runner/wait_quiet.sh status         # is the Mac marked quiet, is it swapping, is its disk full, and who holds the lock
python3 .par/tools/mini_governor --status        # does the governor run, and which big compiles does it hold
```

Every word of `runner_mini.sh` takes `--dry-run`, which says what it would do and changes nothing. The first install, on the Mac mini, with the token on standard input (it is shown nowhere and written nowhere):

```sh
gh api -X POST repos/OWNER/REPO/actions/runners/registration-token --jq .token | bash release/runner/runner_mini.sh install --url https://github.com/OWNER/REPO
gh variable set CI_RUNS_ON --repo OWNER/REPO --body '["self-hosted","cursio-mini"]'
```

The two scripts have self-tests that touch nothing real (stand-ins for the runner, launchd and the network, in a scratch home folder): `bash release/runner/test_runner_mini.sh` and `bash release/runner/test_wait_quiet.sh`.
