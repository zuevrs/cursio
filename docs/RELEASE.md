# Making a release

> For us, the people who make a release. If you only want to use Cursio, start at the [README](../README.md).

This page is for whoever makes a release of Cursio: a dmg for Macs with Apple silicon, on GitHub. A second dmg, for Macs with an Intel processor, is made by hand when somebody asks for it (section E); the release itself, its draft and its checks are the arm64 ones.

A release starts with a **tag** `vX.Y.Z` (or `vX.Y.Z-alpha.N` for a test version) on a commit that is already in `zuevrs/cursio` and already checked. The tag starts the workflow `Release` (`.github/workflows/release.yml`). It builds `Cursio-X.Y.Z-arm64.dmg` on a Mac (a GitHub Mac, or our own Mac mini: see "Where the dmg is built" below) and leaves a **draft** release in that same repository, made with the run's own token: there is no token to make. A person reads the draft and presses **Publish**. Nothing is public before that: a draft is seen only by the people who can write to the repository, and a published release is seen by everyone, because `zuevrs/cursio` is public.

Pushing `main`, pushing a tag and pressing Publish are the owner's to do, or to say yes to.

## The three repositories

Cursio is kept in three repositories, all of them under `zuevrs` on GitHub, and a release is made in only one of them:

- `zuevrs/cursio` is the repository that people see: the code, the issues and the Releases page that the README points to. Its history is the clean one, and it is brought forward from the working repository when a release is made. Everything on this page happens here: the tag, the workflow `Release`, the draft, the secrets of section C and the variable `CI_RUNS_ON` belong to this repository, and the program's update check asks the repository that the release was made in (`CURSIO_RELEASE_REPO`, which the workflow sets to its own).
- `zuevrs/cursio-work` is the working repository, where changes land and are checked every day. A checkout that is worked in has it as `origin`, so `git push origin ...` there goes to the working repository and starts no release: the tag of a release is pushed to `zuevrs/cursio`, by name (step 4 of "B. Every release").
- `zuevrs/cursio-landing` is the page of the web site. It holds no part of the program and no release.

A release is never made from the working repository or from the landing page.

What goes into a release, always these four files: the dmg, its `.sha256`, `SHA256SUMS` and `THIRD-PARTY-LICENSES.txt`. The dmg holds `Cursio.app` and, beside it, a link named `Applications` (`release/make_dmg.sh` makes it); the window of the image shows the app, an arrow and that folder, with no word on it. No page of instructions goes with the release: a person opens the image and drags the app onto Applications. Nothing of Cursio runs at that point, and nothing of it installs itself: macOS asks once, when the app is opened for the first time, if the version is not signed. Beside the four, and not one of them, the release has the dmg once more under a name with no version in it (`Cursio-arm64.dmg`), so that a link can point at it: "The names that never change", in section B.

`release/make_dmg.sh` gives the image the look that `release/dmg` describes: a picture behind the icons and a place for the app and for the `Applications` link. With `DMG_LOOK=0` it makes a plain image instead, which opens in Finder's own window with no picture behind the icons, and it makes the plain image by itself, and says so, when the look cannot be written (no `python3` that runs, no picture to put behind the icons, or a layout that did not go into the image). `release/check_dmg.sh` fails a plain image unless `DMG_LOOK=0` is in its environment, so a plain image is checked with `DMG_LOOK=0 sh release/check_dmg.sh Cursio-X.Y.Z-arm64.dmg`.

## Where the dmg is built

On a GitHub Mac, unless the repository variable `CI_RUNS_ON` is set. Set to `["self-hosted","cursio-mini"]`, the same workflow runs on our own Mac mini, on the runner that `release/RUNNER.md` describes (what it is, what it can reach, how to install and remove it, and what a public repository needs before a stranger's pull request may reach it). On the Mac mini:

- the dmg is built from a clean checkout with plain cargo, the way a person builds it there by hand, and it is **unsigned**: that run never signs and never notarizes, whatever secrets exist;
- `SHA256SUMS`, the `.sha256` of the dmg and the notes are made by the same steps as on a GitHub Mac, and the same four files, with the copy of the dmg under the name that never changes, are kept on the run's page and in the draft;
- the job waits while the Mac is marked quiet for a measurement, while it is swapping (more than 75% of its swap in use and less than half of its memory free) and while its disk has less than 15 GB free (90 minutes at most in all), so a release started on a busy day may start late; the job's limit of 150 minutes counts that wait too. While it builds, a governor on the machine may hold its compile, stopped and never ended, until an older big compile has ended; `release/RUNNER.md` ("What keeps the Mac mini calm") says what it does and gives each number;
- what the owner does to publish is the same as anywhere (step 8 below): untick `Set as a pre-release`, tick `Set as the latest release`, press the green button;
- to go back to GitHub's Macs, delete the variable.

## A. Once, before the first release

### A1. Try the workflow without making a release

Open a pull request that changes a file under `release/`. The workflow then runs as a **trial**: it builds the dmg, keeps it on the run's page for 14 days, and makes no release. Once the workflow is on `main`, **Actions**, **Release**, **Run workflow** with mode `trial` does the same by hand.

Read the summary page of the run:

- how many minutes the build took (a cold macOS build is long; the second one, with the cache, is shorter);
- the line `minos ..., sdk ...` (`minos` is the oldest macOS the program runs on; `sdk` is the SDK the program says it was linked with: `bundle.sh` sets it to 26.2 after the link, `CURSIO_LINK_SDK`, so that macOS 26 draws the window's three buttons at their full size, and it is not the SDK of the machine that built it);
- whether the programs for Linux computers, the program for Windows computers (when one was given) and the new icon are inside;
- any warning, for example `bundle.sh built the program again`.

Then download the files from the run's page (they come as one zip), unzip them, and look at the dmg on a Mac: `sh release/check_dmg.sh Cursio-X.Y.Z-arm64.dmg` mounts it read-only, checks the app, the link to `/Applications`, the places of both icons and the picture behind them (of the window's size, with no word on it), and ejects it.

## B. Every release

1. **Check the commit that will be tagged.** All the checks of the project pass on exactly that commit: the jobs of `CI` on GitHub, `cargo deny fetch && cargo deny --all-features check` (the job `Dependencies` of `CI` runs all of it: advisories, licences, bans and sources; a new advisory is the one that fails with no change of ours), the whole test run and the pictures check.
2. **Set the version.** `Cargo.toml` says it, and `bundle.sh` copies it into the app. Change `Cargo.toml`, `Cargo.lock` and the sentence of `README.md` that says which alpha this is, together in one commit: `cargo test release_version_tests` says which one was forgotten. No scene, script or test is mended by hand, and only the pictures that show the digits are drawn again and approved; the last section of this page, "Bumping the version", lists every place that names the version and how each one follows. The tag must be `v` and then that text, or the run stops at once.
3. **Bring `zuevrs/cursio` to that commit** (the owner's word): the commit that is tagged is in the repository that makes the release, and not only in the working one.
4. **Tag, and push that tag by name** (the owner's word). `VERSION` is the version of `Cargo.toml`, the text that `cursio --version` says after the word `cursio`. `RELEASE_REMOTE` is a remote that names `zuevrs/cursio`; the `origin` of a checkout of the working repository names `zuevrs/cursio-work`, and a tag pushed there starts nothing:

   ```sh
   git tag -a vVERSION COMMIT -m "Cursio VERSION"
   git push RELEASE_REMOTE vVERSION
   ```

   Never `git push --tags`: an old local tag would go with it.
5. **Wait for `Release`** on the Actions tab. When it is green, the draft release is there, with the four files and the copy of the dmg under the name that never changes. (The workflow `CI` also starts its macOS job on a `v*` tag. That is the same commit looked at a second time. The head of `release.yml` says how to stop it.)
6. **Look at it the way a stranger will.** Download the dmg with a browser (that gives it the mark that a real download has). Use a Mac user account that never ran Cursio (System Settings, Users & Groups, add a standard user; delete it after). Open the image, drag the app onto Applications and open it from there with nothing else to read, as a person does: the first open (a version that is not signed is stopped once by macOS, in Privacy & Security), then each permission when it comes up. Do it on macOS 15 and on macOS 26. Write down where you were stuck, and mend the app: neither the image nor the release carries a page of instructions.
7. **Write what changed.** When the tree has a text for this version in `release/` (`WHAT_CHANGED_alpha2.md` for `X.Y.Z-alpha.2`: the name is the word after the hyphen, with its dot taken out), the draft's notes already hold it: read it, and mend what is wrong. When it has none, the notes end with a bold line, `WHAT CHANGED: write it here, then press Publish.` Edit the draft and replace that line. Then give this version's section of `CHANGELOG.md` its `### In short` lines, as its first area: one to four lines of at most 90 letters, with no full stop at the end. The card of an update shows them to a person who comes from an earlier version (`src/workspace/whats_new_notes.rs`; a test holds every version to them), and a version without them is read from the first line of each of its areas, which reads worse.
8. **Publish.** The workflow marks the draft of a version with a hyphen (`X.Y.Z-alpha.N`) as **Pre-release**. BEFORE you press the green button, untick `Set as a pre-release` and tick `Set as the latest release`, an alpha too: Cursio's own update check asks GitHub for the latest release (`src/update_check.rs` reads `/releases/latest`), and a repository whose releases are all pre-releases answers it with none, so a later alpha would never see an earlier one. Then press the green button.

**The program for Windows computers.** "Install Cursio" can set up a Windows PC from the Mac app only when the app carries `cursio-windows-x86_64.exe` in its `Contents/Resources/remote` folder, beside the two programs for Linux. A Mac cannot link it, so it is the file that a Windows computer made of the very commit that is tagged: `cargo build --locked --release --no-default-features` there, with the same `--remap-path-prefix` flag for its cargo home that the Build step gives (see "What a built program must not carry"), and `target\release\cursio.exe` is the file. `CURSIO_WINDOWS_EXE=/path/to/cursio.exe ./bundle.sh` puts it in, after looking that it begins with `MZ`, and stops on a file that does not. To carry it in a run of `release.yml`, set `CURSIO_WINDOWS_EXE` in the env of the job `dmg` (the comment under `CURSIO_LINUX` says it) and have the file at that path before `Bundle Cursio.app`; `Look at what was made` then stops the run when the app has not got it. It adds its own size to the app and to the dmg (a program with no window, so far less than the program of the app; nothing here measured it: no Windows computer made one for this page). "Install Cursio" runs what it sent with `--build` before it switches to it, so a file made of another commit is refused there (`NOT_THE_BUILD`: nothing is switched). Without the variable the app is made as before, a release says `no program for Windows in the app`, and a Windows PC is told which file it needs.

**The installer takes the same files.** `release/install.sh` (the one-line installer) reads the same two files of a release as the update check: the image `Cursio-X.Y.Z-arm64.dmg` and the `.sha256` beside it, whose names `src/update_check/download.rs` makes. So an asset is never renamed on one side only: to rename one, change `release/install.sh` and `src/update_check.rs` together, in one commit. No job runs `sh release/install_test.sh`: it is run by hand, on a Mac. It makes a stand-in release, tries the installer on it, and reads `src/update_check/download.rs` to see that the names, the limits and the hosts of the installer are still the update check's.

**The names that never change.** Every release carries each of its two files once more under a name with no version in it: `Cursio-arm64.dmg`, a copy of `Cursio-X.Y.Z-arm64.dmg`, and `cursio-windows-x64.zip`, a copy of `cursio-X.Y.Z-windows-x64.zip`. GitHub sends `https://github.com/zuevrs/cursio/releases/latest/download/NAME` to the file called NAME in the newest release, so the Download buttons of the site point at those two addresses and start the download by themselves, with no page of files to choose from. The two names are never renamed: a button, or a link that somebody copied into a page or a post, cannot be mended afterwards.

- **Nothing in the program reads them.** The update check and `release/install.sh` take the versioned names and the `.sha256` beside them, as above, and the versioned files stay exactly as they are. Only a person's browser asks for a stable name, and `src/update_check/asset_tests.rs` holds that the program's own name functions never give one.
- **`release/stable_names.sh DIR VERSION` makes them:** each stable file is a byte-for-byte copy of its versioned file, made only when that file is in DIR, and when DIR has a `SHA256SUMS` it gets one line for each copy (the same hash under the other name). A second run changes nothing. `release.yml` calls it in the step `Checksums and notes`, right after the sums are made, and the job `DRAFT release` uploads the dmg's copy with the other files. The zip for Windows is put on the release by another step than that workflow: whoever does it calls the same script on the folder that holds the zip, and uploads `cursio-windows-x64.zip` together with the changed `SHA256SUMS`.
- **To check a file whichever of its two names it has,** run `shasum -a 256 --ignore-missing -c SHA256SUMS` in the folder that holds the file and `SHA256SUMS` (it is the line that the notes of the release print). It passes with only the versioned file or only the copy, fails for a file that is not what the release made, and fails too when it finds no file of the list at all (a copy that a browser renamed), so it never passes by checking nothing. The line of `docs/INSTALL.md`, `shasum -a 256 -c Cursio-X.Y.Z-arm64.dmg.sha256`, needs no change: the `.sha256` files are not touched.
- **After Publish, look at the address:** `curl -sIL https://github.com/zuevrs/cursio/releases/latest/download/Cursio-arm64.dmg` must end in `200`. A draft and a pre-release have no `latest`, so the untick and the tick of step 8 matter here too. The buttons of the landing change to these addresses only once a release carries the files and that answer is 200.
- `sh release/stable_names_test.sh` shows each case with stand-in files: no job runs it, it is run by hand, like the other `release/*_test.sh`.

## C. Signing and notarization, when the Apple account exists

Until then the dmg is not signed with an Apple developer account, and macOS stops it once, the first time it is opened. The workflow already has the signing steps. They stay off until all six secrets below exist, and they never run for a pull request.

Apple says that the Account Holder signs an app for direct download. So the owner does these, once:

1. **Enrol** in the Apple Developer Program (about 99 USD a year; an Apple Account with two-factor authentication and the legal name; an organization needs a D-U-N-S number and a public website, which can take days or weeks).
2. **Make a "Developer ID Application" certificate.** In Keychain Access: Certificate Assistant, Request a Certificate from a Certificate Authority, save it to disk. On developer.apple.com: Certificates, the **+**, Developer ID Application, upload the request, download the `.cer` file and double-click it. In Keychain Access, under My Certificates, right-click the certificate, Export, as a `.p12` file with a password.
3. **Make an App Store Connect API key.** On appstoreconnect.apple.com: Users and Access, Integrations, Team Keys, Generate (name it `Cursio notarization`). Download `AuthKey_XXXXXXXXXX.p8` (Apple gives it once). Write down the Key ID and the Issuer ID.
4. **Add six secrets** in `zuevrs/cursio` (on github.com open the repository, then Settings, Secrets and variables, Actions, and on the Secrets tab click New repository secret for each):
   - `MACOS_CERT_P12_BASE64`: the `.p12` as text (`base64 -i the.p12 | pbcopy` copies it)
   - `MACOS_CERT_PASSWORD`: the password of the `.p12`
   - `MACOS_SIGN_IDENTITY`: the certificate's name, as `security find-identity -v -p codesigning` prints it between quotes, for example `Developer ID Application: Name Surname (ABCDE12345)`
   - `NOTARY_KEY_P8_BASE64`: the `.p8` as text (`base64 -i AuthKey_X.p8 | pbcopy`)
   - `NOTARY_KEY_ID`: the Key ID
   - `NOTARY_ISSUER_ID`: the Issuer ID

   Then keep the `.p12` and the `.p8` in a password manager and delete them from Downloads. They are keys.
5. **Try the signed way once as a trial** (Actions, Release, Run workflow, mode `trial`, on `main`). With the six secrets it signs, has Apple notarize the app and the dmg (Apple says this usually takes less than an hour), staples the tickets, and keeps the dmg on the run's page. Nothing is published. If only some of the six are set, the run says so in a warning and signs nothing.
6. **Run the first signed build on a real Mac before it is published:** dictation (the microphone), a shell, an agent, the browser tools and `cursio screen`. A signed app with the hardened runtime refuses what it has no entitlement for, and the refusal shows at that use, not at the start. Add what is missing to `release/Cursio.entitlements` (today only the microphone is in it).
7. **Read the notes of the draft.** After a notarized release they say that it is signed and notarized by Apple, so that it opens with a double-click, and the line that says it is not signed is gone. Nothing else changes: the image holds the app and the link to Applications, signed or not.

## When signing starts

Nothing here is in `release.yml` yet, because no secret exists yet. Do the three things in this order, before the first tag that signs. They keep the keys away from a branch (a branch of this repository can edit `release.yml` and read every repository secret in a run of its own) and keep an old cache out of what is signed.

1. **Make an Environment for the signing.** On github.com: Settings, Environments, New environment, name it `release`. Under Deployment branches and tags choose Selected branches and tags and add one rule: type Tag, name pattern `v*`. Tick Required reviewers and add yourself: the click is the check that a `v*` tag is yours. Add the six secrets of step C4 on that page, as Environment secrets, and delete any copy under Settings, Secrets and variables, Actions. (`zuevrs/cursio` is public, and a public repository has Environments free.)
2. **Name it in the one job that signs.** Put `environment: release` into that job of `release.yml`, in the same change in which the secrets move: a job that does not name the Environment sees none of its six secrets, and a job that names it is refused on a branch or a pull request. So a trial on `main` no longer signs, and the first signed build is the draft of the first tag, which stays private until you Publish it. To keep the trials of the build as they are, move the steps that sign into a job of their own that needs the build job, runs only for a tag and names the Environment; the build job does not.
3. **Build the app that is signed with no `rust-cache`.** Take that step out of the job that builds it: an entry that an earlier run wrote would be linked into the app that is signed. The run gets longer, so measure one run first: read its minutes on the page of the run, once with the step and once without, and write the two numbers here.

## D. When something goes wrong

- **`Version and names` stops** (at the start of the run, before anything is built): the tag is not `v` and the version of `Cargo.toml`, or the version is not like `X.Y.Z` or `X.Y.Z-alpha.N`. Delete the tag (`git push origin :refs/tags/vX`), mend, and tag again. `sh release/check_tag_test.sh` shows the cases.
- **The job `DRAFT release` says `Cursio-arm64.dmg is not among the files of the build`:** the step `Checksums and notes` ran `release/stable_names.sh` and it found no `Cursio-X.Y.Z-arm64.dmg` in `dist` to copy (the lines of the script in that step's log begin `stable_names:` and say which file it looked for). Either the run was not an arm64 one, or the name of the dmg was changed on one side only (see "The names that never change" in section B).
- **`Look at what was made` stops a draft** and says the app has not both programs for Linux computers: read the log of `bundle.sh` just above. To make the app without them on purpose, in `release.yml` take the first `#` away from the line `# CURSIO_LINUX: "0"` (near the top of the job `dmg`).
- **`Look at what was made` says `CURSIO_WINDOWS_EXE names the program for Windows computers and the app has not got it`:** the variable is set and the app has not got the file; read the log of `bundle.sh` just above (a file that does not begin with `MZ` stops `bundle.sh` itself, with its path). `sh release/bundle_arch_test.sh` shows each case with stand-in files.
- **`Look at what was made` says `the program is not arm64` (or `not x86_64`):** the program inside the app is for another processor than the run's `arch`. `bundle.sh` stops first, with the same words, when it is told the processor (`CURSIO_MAC_ARCH`). Read its log just above; nothing from that run goes on a release. `sh release/bundle_arch_test.sh` shows each case with stand-in programs.
- **`Apple did not accept`:** Apple's log is printed in the step. The usual causes are a file that is not signed, no hardened runtime, no secure timestamp.
- **The job `DRAFT release` stops** (the run is not allowed to write to the repository: Settings, Actions, General, Workflow permissions; or a release of that tag that is already there): mend it, then on the run's page click **Re-run failed jobs**. The build is not made again. To use a tag a second time, delete the draft in the web page first. A published release is never replaced under the same tag.
- **The first run after the line `--remap-path-prefix` was added is slow, once:** the Build step of `release.yml` gives cargo `RUSTFLAGS=--remap-path-prefix=$HOME/.cargo=/cargo` (one flag, and nothing else may be added to it without a new look), so that the app and the two programs for Linux computers name the files of their libraries `/cargo/registry/...` and not with the build account's home folder. That is another build for cargo, so the first run compiles every crate again: the cache holds crates built without the flag, and cargo does not use them. If every later run is still that slow, the cache entry of this `Cargo.lock` was written before the flag and is not written again: add the line `key: remap` under `shared-key: release` of the cache step once, which makes a new entry. A release built by hand with `bundle.sh` and `CURSIO_RELEASE_REPO` set gets the same flag (see "What a built program must not carry"), so the first one of those is slow too.
- **The build is slow:** `zuevrs/cursio` is public, so GitHub's Macs cost it nothing, and a slow run is only slow (a cold cache makes it long; see A1). In a private repository macOS minutes count ten times (the head of `.github/workflows/ci.yml`). On our own Mac mini (see "Where the dmg is built") they cost nothing.
- **A job on the Mac mini stays at `Wait for a quiet Mac`:** the Mac is marked quiet for a measurement, it is swapping (the swap is over `WAIT_QUIET_SWAP` percent AND the free memory is under `WAIT_QUIET_FREE` percent), its disk has less than `WAIT_QUIET_DISK_GB` GB free, or another job holds its one lock. `bash release/runner/wait_quiet.sh status` says which and for how long; after 90 minutes the job fails with a plain line, and **Re-run failed jobs** starts it again. `bash release/runner/runner_mini.sh status` says whether the runner is alive.
- **The `Build` step on the Mac mini stands still, though nothing waited:** the governor of the machine (set up on the Mac mini itself, not in this repository) holds the compile of the job while an older big compile runs. A hold ends by itself after 45 minutes at the latest, and the job's 150 minutes count it. Whoever looks after the Mac mini can see what is held and stop the governor (it lets go of everything it holds first); `release/RUNNER.md` ("What keeps the Mac mini calm") says what it does. If the whole machine is slow and its swap is full, the size of its compile pool is the other lever, and it is not changed while a job runs.

## What a built program must not carry

A program that cargo links carries the path of every library file it was built from, and those paths begin with the home folder of the account that built it: a panic in a library prints `/Users/NAME/.cargo/registry/src/...`, and a build of Cursio names that folder over a thousand times. It also carries its symbol table, the name of every function, which a release has no use for (about 90 MB of a program of 220). When `CURSIO_RELEASE_REPO` is set (a release: the job `dmg` of `release.yml` sets it, and so does anyone who builds the dmg by hand), `bundle.sh` takes both out; a bundle that anyone builds for themselves is built as it always was and keeps them.

- **The path:** `RUSTFLAGS=--remap-path-prefix=$CARGO_HOME=/cargo` (`$HOME/.cargo` when `CARGO_HOME` is not set), one flag, for the app and for the two programs for Linux computers: the flag of the Build step of `release.yml`, so a `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` that is already there is left as it is, and that step's value stays the only one.
- **The symbols:** `strip -S -x` on the program inside the app (the program that cargo made stays as it was, so the workflow can still see that `bundle.sh` did not build it again; the signature is made after the strip), and `CARGO_PROFILE_RELEASE_STRIP=symbols` for the two programs for Linux computers, which `bundle.sh` builds in a folder of their own. It takes out the debug entries too, where a build has them (they name the folder of every object file). A crash of a stripped program shows addresses and no names of functions.
- `[profile.release]` of `Cargo.toml` says neither: the gate and every person's own build use it as it stands, and a test reads it.

To look at a built program for the folder of whoever built it, read it as text. The `strings` of a Mac skips the symbol table, so `grep -a` is the one to use. Run it on the machine that built the program, from the folder that holds `Cursio.app`:

```sh
for program in Cursio.app/Contents/MacOS/cursio Cursio.app/Contents/Resources/remote/*; do
    echo "== $program"
    LC_ALL=C grep -a -o -F "$HOME" "$program" | sort | uniq -c
done
```

A program with nothing under its line is clean. The strip does not take a path out of the program's data, and the flag does not take a symbol out: look after both. To see every home folder that a program names, whoever's it is: `LC_ALL=C grep -a -o -e '/Users/[A-Za-z0-9._-]*' -e '/home/[A-Za-z0-9._-]*' PROGRAM | sort | uniq -c`; the folders of an example in the program's own words are in that list, and are not the builder's. `sh release/bundle_arch_test.sh` shows each of these cases with stand-in programs: the flag, the strip, a `RUSTFLAGS` of the caller, and a bundle that is not a release.

`sh release/check_home.sh Cursio.app` is the first look in one command, for the program and for every file of `Contents/Resources/remote` (the two programs for Linux computers and the one for Windows), with `$HOME` as the folder (the Mac's: a program built on a Windows computer names that computer's folders, which this does not look for, so its cargo home is remapped there as it is here): it counts every mention and ends with 1 when a program has one. The step `Look at what was made` of `release.yml` runs it on the app that was just built, so a run whose program names the folder stops there and no draft is made; `sh release/check_home_test.sh` shows its cases with stand-in programs.

## How big the app is

The size pass (b1852), on the program of a trial bundle of 2026-11-25: the default release profile, which holds only `incremental`, and a program that is 98% of the app. Nothing was built for it: every number is of a copy of that program, and nothing of the build changed.

- **The strip** (`strip -S -x`, which `bundle.sh` does to the program of a release since b1719): the program is 112,854,224 bytes and 88,324,288 after (-21.7%); the app is 112,680 KiB and 88,724 after. In the dmg it is far less, because symbols compress well: `gzip -9` of the program gives 38.9 MB and 35.3 after (-9.2%), and `xz -6`, which stands for the lzma of the default `ULMO` dmg, 25.1 MB and 23.1 after (-7.9%). The strip is for the disk, not for the download. The dmg itself was not made: a run that may not mount an image cannot.
- **`panic = "abort"` is not a free win.** It is one setting for the whole program and every library in it, and things here catch a panic on purpose: the Thread turns a row that cannot be drawn into a placeholder (`chat_ui/undrawable.rs`), the thread that writes the layout lives on after a write that panicked (`config/layout_writer.rs`, also in the program for Linux computers, which is the same crate), `window_log::catch_quietly`, and in the libraries `async-task`, `async-executor`, `futures-util`, `rayon-core`, `mlua`, `objc2` and `gpui` (a look for `catch_unwind` in the sources of the 430 crates of the macOS build). With abort each of them ends the window, or the server that holds the panes.
- **`lto = "fat"` with `codegen-units = 1`** changes nothing that a person sees; its size and its time are not measured. It is a build of the whole program on a quiet Mac, each build in a target folder of its own so that the default one stays as it is:

      cargo build --locked --release --target-dir target/size_before
      CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 cargo build --locked --release --target-dir target/size_lto

  Then `wc -c` of the two programs, `strip -S -x` on a copy of each, and `gzip -9` and `xz -6` of those, as above. Only when the numbers are worth it does `[profile.release]` get a line (a test reads that table: `outbound_tests::release_strip`) or a profile of its own.

## E. A dmg for Macs with an Intel processor

Every release, every tag and every draft is the arm64 one, with the checks that it always had. A second dmg, `Cursio-X.Y.Z-x86_64.dmg`, is made only when somebody asks for it, and it is no part of a draft or of the four files above:

1. **Run the build.** Actions, **Release**, **Run workflow**, from the tag of the version (or from `main`, for a look), mode `trial`, `arch` `x86_64`. The form says `arm64` when nobody chooses, a pushed tag and a pull request are always arm64, and `arch` `x86_64` with mode `draft` stops at `Version and names`. It is the same workflow with one difference: cargo makes the program for `x86_64-apple-darwin` on the Mac that runs it (a cross build, with a cache of its own, so the first run compiles every crate), `bundle.sh` bundles that program, and `Look at what was made` stops the run when `lipo -archs` of the program in the app says anything but `x86_64`. The list of licences is made for that build: it has two crates that the arm64 list has not. On our own Mac the toolchain is the machine's, so run `rustup target add x86_64-apple-darwin` there once, as for the two Linux targets (a GitHub Mac gets the target from the workflow).
2. **Open it on an Intel Mac.** The Macs that build (a GitHub Mac and our own) have Apple silicon, so nothing on them runs the program on an Intel processor, and Rosetta only shows that it starts. Before the file goes anywhere, a person opens it on an Intel Mac: the window opens, a shell runs and an agent answers. Start with `sh release/check_dmg.sh Cursio-X.Y.Z-x86_64.dmg` there: besides what it checks for every image, it stops when the name of the image says one CPU and the program inside is for the other (`sh release/check_dmg_arch_test.sh` shows the cases).
3. **Put it on the release by hand**, on the draft or on a published release: the dmg from the run's page and its `.sha256`, under exactly those names (the update check of the program asks a release for the file of its own processor by name: `intel_dmg_name` in `src/update_check/download.rs`). `SHA256SUMS` does not list it; the `.sha256` beside it is the sum to check. Say in the notes that the file is there.

A release with no such file gives a Mac with an Intel processor nothing: the About page says `No download for this Mac`, and it never takes the arm64 file in its place. A Mac with Apple silicon never takes the Intel file.

## The new form of the icon

- macOS 26 draws the icon in the Mac's own look (light, dark, tinted, clear) from `Assets.car`, which `actool` of Xcode 26 makes from the package `icon/AppIcon.icon`.
- A Mac that has only the Command Line Tools (a build machine) has no `actool`: `bundle.sh` then takes the finished `release/icon/Assets.car`, but only while `release/icon/Assets.car.made` says it was made from the package as it is now. If the package has changed since, the build prints `release/icon/Assets.car is OLD` and the old form of the icon is used.
- So when `icon/AppIcon.icon` changes, run `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer sh icon/make_assets_car.sh` with an Xcode 26 and commit the two files it writes: `release/icon/Assets.car` and `release/icon/Assets.car.made`.
- The log of `bundle.sh` says which one it took (`note: no actool here; taking the precompiled release/icon/Assets.car (Xcode 26.6)`), and the summary of a trial run says `icon: new form (Assets.car)` when the app has the new form. `sh release/icon_put_test.sh` shows the cases of the choice.

## Moving an adapter's version

Claude Code, Codex and pi speak ACP through an npm adapter, and the card of each agent pins the exact version of it that was tried with the real agent: `npx -y PACKAGE@VERSION` in `src/vendors/claude.rs`, `codex.rs` and `pi.rs`. The table of agents in `src/agents.rs` reads each card (`Row::CardChat`), so it holds no number of its own. Cursio installs that version and no other, and it never asks the registry which version is the newest: there is no setting, no network call and no check for it. A version moves only by one deliberate commit, in this order:

1. Read the adapter's own release notes, from the pinned version to the new one. Write down what changed that the cards or the window depend on (modes, options, tool names, what it says on a refusal).
2. Record the frame again from the new version into the fixture of that agent in `src/vendors/fixtures/` (its `_facts.version` is the new number), and mend what the card says where the new frame says otherwise.
3. Change the number in the card. `cargo test adapter_pin_tests` fails when a card names another version than its frame, when the table of agents starts an adapter at another version than its card, or when a card names no exact version. Then `rg` the old number and mend the places that quote it (the docs, and the tests of `src/agents.rs` that name a line).
4. Whoever makes the release does ONE real check of the new version with the real agent, and writes its result in the commit.

A computer that has another version installed (an older one, or a newer one that an earlier Cursio took) gets the pinned one installed beside it in the background as a window starts (no Thread is needed and no day's gate stands before it: a try that failed is waited out for half an hour), and takes it on the start after that; the old folder is tidied away by the same rule as before. `cursio adapters update NAME` does the same at once, and so does **Move now** on the Agents page, which also says why when it cannot.

## Bumping the version

Three places name the version by hand, and one commit changes them together. Every other place reads it, follows it by itself, or is a made-up example.

| Place | How it follows the bump |
| --- | --- |
| `Cargo.toml`, the line `version` | By hand, first: the one source of the number. |
| `Cargo.lock`, the entry `cursio` | By hand, in the same commit (`cargo update -p cursio --offline`). A build with `--locked` refuses an old one. |
| `README.md`, the sentence that says which alpha this is | By hand. `release_version_tests` fails if it names another version. |
| `bundle.sh` (the app's `CFBundleShortVersionString`), `release/check_tag.sh`, `release.yml` | Read from `Cargo.toml`. `release/make_dmg.sh` and `release/check_dmg.sh` read the app's own `Info.plist`. |
| The program: `--version`, About, the update notice, What's new, the stamp of a new plugin's SDK | `env!("CARGO_PKG_VERSION")`: they follow by themselves. |
| The scenes and scripts of the update notice, What's new and Computers (`version_stand.sh`, four e2e scripts) | They ask the binary for `--version`. No number of the build is written in them. |
| The pictures that show the digits (`golden_update_*`, `golden_whats_new_*`) | They move with the version. Draw them again, look that only the digits differ, then approve. |
| `release/check_tag_test.sh`, the tests of the update ladder, of the cards and of the rows | Made-up versions that try the code, not the release. They stay as they are. |
| This page | Words (`vVERSION`, `<version>`), never a number. |
