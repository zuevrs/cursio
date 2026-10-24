# Making a release

This page is for whoever makes a release of Cursio: a dmg for Macs with Apple silicon, on GitHub.

A release starts with a **tag** `vX.Y.Z` (or `vX.Y.Z-alpha.1` for a test version) on a commit that is already on GitHub and already checked. The tag starts the workflow `Release` (`.github/workflows/release.yml`). It builds `Cursio-X.Y.Z-arm64.dmg` on a GitHub Mac and leaves a **draft** release. A person reads the draft and presses **Publish**. Nothing is public before that.

Pushing `main`, pushing a tag and pressing Publish are the owner's to do, or to say yes to.

What goes into a release, always these five files: the dmg, its `.sha256`, `SHA256SUMS`, `THIRD-PARTY-LICENSES.txt` and `INSTALL.md`.

## A. Once, before the first release

### A1. Make the repository for the downloads (in the GitHub web page)

The source stays where it is. The downloads go to a small repository of their own, so that people can get the dmg without the source. Its name is not fixed; this page writes `OWNER/NAME`.

1. On github.com click the **+** at the top right, then **New repository**.
2. Choose the owner and a name. Choose **Public**. Tick **Add a README file**. (The repository needs one commit before a release can be made in it.) Click **Create repository**.
3. Open the README of that new repository, click the pencil, replace its text with the text of `release/DOWNLOADS_README.md` (write the real `OWNER/NAME` in place of the placeholders), and click **Commit changes**.

### A2. Make a token that may write to that repository only (in the GitHub web page)

1. Click your picture at the top right, then **Settings**. At the bottom of the left list click **Developer settings**.
2. Click **Personal access tokens**, then **Fine-grained tokens**, then **Generate new token**.
3. Give it a name, for example `Cursio releases`. Choose an expiry date. (A fine-grained token expires: write the date down, and make a new token before it.)
4. Under **Resource owner** choose the owner of the downloads repository.
5. Under **Repository access** choose **Only select repositories** and pick the downloads repository, nothing else.
6. Under **Permissions**, open **Repository permissions**, find **Contents** and set it to **Read and write**.
7. Click **Generate token**. Copy the token now: GitHub shows it only once.

### A3. Tell the code repository about it (in the GitHub web page)

Open the repository that holds the code, then **Settings**, then **Secrets and variables**, then **Actions**.

1. On the **Secrets** tab click **New repository secret**. Name: `RELEASES_TOKEN`. Secret: paste the token. Click **Add secret**.
2. On the **Variables** tab click **New repository variable**. Name: `RELEASE_REPO`. Value: `OWNER/NAME` of the downloads repository. Click **Add variable**.

The workflow makes the draft in the downloads repository only when both are set. With neither, it makes the draft in the code repository. With only one, it does the same and says so in a warning.

### A4. Try the workflow without making a release

Open a pull request that changes a file under `release/`. The workflow then runs as a **trial**: it builds the dmg, keeps it on the run's page for 14 days, and makes no release. Once the workflow is on `main`, **Actions**, **Release**, **Run workflow** with mode `trial` does the same by hand.

Read the summary page of the run:

- how many minutes the build took (a cold macOS build is long; the second one, with the cache, is shorter);
- the line `minos ..., sdk ...` (the system the program is built for);
- whether the programs for Linux computers and the new icon are inside;
- any warning, for example `bundle.sh built the program again`.

Then download the files from the run's page (they come as one zip), unzip them, and look at the dmg on a Mac: `sh release/check_dmg.sh Cursio-X.Y.Z-arm64.dmg` mounts it, checks it and ejects it.

## B. Every release

1. **Check the commit that will be tagged.** All the checks of the project pass on exactly that commit: the jobs of `CI` on GitHub, `cargo deny fetch && cargo deny --all-features check advisories` (a new advisory fails with no change of ours), the whole test run and the pictures check.
2. **Set the version.** `Cargo.toml` says it, and `bundle.sh` copies it into the app. Change `Cargo.toml` and `Cargo.lock` together in one commit. Mend any test that names the old version to the new one. The tag must be `v` and then that text, or the run stops at once.
3. **Push `main`** (the owner's word).
4. **Tag, and push that tag by name** (the owner's word):

   ```sh
   git tag -a v0.1.0-alpha.1 COMMIT -m "Cursio 0.1.0-alpha.1"
   git push origin v0.1.0-alpha.1
   ```

   Never `git push --tags`: an old local tag would go with it.
5. **Wait for `Release`** on the Actions tab. When it is green, the draft release is there, with the five files. (The workflow `CI` also starts its macOS job on a `v*` tag. That is the same commit looked at a second time. The head of `release.yml` says how to stop it.)
6. **Look at it the way a stranger will.** Download the dmg with a browser (that gives it the mark that a real download has). Use a Mac user account that never ran Cursio (System Settings, Users & Groups, add a standard user; delete it after). Follow `docs/INSTALL.md` word by word: the first open, Open Anyway, each permission when it comes up. Do it on macOS 15 and on macOS 26. Write down anything the page did not say, and mend the page.
7. **Write what changed.** The draft's notes end with a bold line, `WHAT CHANGED: write it here, then press Publish.` Edit the draft and replace that line.
8. **Publish.** Press the green button on the draft. A release of a version with a hyphen is marked **Pre-release**.

## C. Signing and notarization, when the Apple account exists

Until then the dmg is not signed with an Apple developer account, and `INSTALL.md` says how to open it. The workflow already has the signing steps. They stay off until all six secrets below exist, and they never run for a pull request.

Apple says that the Account Holder signs an app for direct download. So the owner does these, once:

1. **Enrol** in the Apple Developer Program (about 99 USD a year; an Apple Account with two-factor authentication and the legal name; an organization needs a D-U-N-S number and a public website, which can take days or weeks).
2. **Make a "Developer ID Application" certificate.** In Keychain Access: Certificate Assistant, Request a Certificate from a Certificate Authority, save it to disk. On developer.apple.com: Certificates, the **+**, Developer ID Application, upload the request, download the `.cer` file and double-click it. In Keychain Access, under My Certificates, right-click the certificate, Export, as a `.p12` file with a password.
3. **Make an App Store Connect API key.** On appstoreconnect.apple.com: Users and Access, Integrations, Team Keys, Generate (name it `Cursio notarization`). Download `AuthKey_XXXXXXXXXX.p8` (Apple gives it once). Write down the Key ID and the Issuer ID.
4. **Add six secrets** in the code repository (Settings, Secrets and variables, Actions, as in A3):
   - `MACOS_CERT_P12_BASE64`: the `.p12` as text (`base64 -i the.p12 | pbcopy` copies it)
   - `MACOS_CERT_PASSWORD`: the password of the `.p12`
   - `MACOS_SIGN_IDENTITY`: the certificate's name, as `security find-identity -v -p codesigning` prints it between quotes, for example `Developer ID Application: Name Surname (ABCDE12345)`
   - `NOTARY_KEY_P8_BASE64`: the `.p8` as text (`base64 -i AuthKey_X.p8 | pbcopy`)
   - `NOTARY_KEY_ID`: the Key ID
   - `NOTARY_ISSUER_ID`: the Issuer ID

   Then keep the `.p12` and the `.p8` in a password manager and delete them from Downloads. They are keys.
5. **Try the signed way once as a trial** (Actions, Release, Run workflow, mode `trial`, on `main`). With the six secrets it signs, has Apple notarize the app and the dmg (Apple says this usually takes less than an hour), staples the tickets, and keeps the dmg on the run's page. Nothing is published. If only some of the six are set, the run says so in a warning and signs nothing.
6. **Run the first signed build on a real Mac before it is published:** dictation (the microphone), a shell, an agent, the browser tools and `cursio screen`. A signed app with the hardened runtime refuses what it has no entitlement for, and the refusal shows at that use, not at the start. Add what is missing to `release/Cursio.entitlements` (today only the microphone is in it).
7. **Change the page.** After a notarized release, section 3 of `docs/INSTALL.md` ("Open it the first time") shrinks to one line: open Cursio, and click Open if macOS asks once.

## D. When something goes wrong

- **`Version and names` stops** (at the start of the run, before anything is built): the tag is not `v` and the version of `Cargo.toml`, or the version is not like `0.1.0` or `0.1.0-alpha.1`. Delete the tag (`git push origin :refs/tags/vX`), mend, and tag again. `sh release/check_tag_test.sh` shows the cases.
- **`Look at what was made` stops a draft** and says the app has not both programs for Linux computers: read the log of `bundle.sh` just above. To make the app without them on purpose, in `release.yml` take the first `#` away from the line `# CURSIO_LINUX: "0"` (near the top of the job `dmg`).
- **`Apple did not accept`:** Apple's log is printed in the step. The usual causes are a file that is not signed, no hardened runtime, no secure timestamp.
- **The job `DRAFT release` stops** (a token that is not allowed, or a release of that tag that is already there): mend it, then on the run's page click **Re-run failed jobs**. The build is not made again. To use a tag a second time, delete the draft in the web page first. A published release is never replaced under the same tag.
- **The build is slow, or over the free minutes:** in a private repository macOS minutes count ten times (the head of `.github/workflows/ci.yml`). A public repository pays nothing.
