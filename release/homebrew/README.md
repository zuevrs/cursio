# Homebrew formula for Cursio (a draft)

`cursio.rb` is a draft. There is no tap, nothing is published, and nothing was created on GitHub.

## What it does, once it is published

`brew install cursio-dev/tap/cursio` would have Homebrew download the release's own `Cursio-VERSION-arm64.dmg` with its own curl (which puts no
quarantine mark on what it writes), check it against `sha256`, open the image and put `Cursio.app` in its folders. `caveats` then prints the
command that opens it and the command that links it into `~/Applications`. It is the same file that `release/install.sh` and the update check read.

It is a formula and not a cask on purpose: Homebrew 5.0 disables the casks that Gatekeeper does not pass (from September 2026), and Cursio has no
Apple Developer ID yet.

## What is NOT done

- **No tap.** A tap is a repository of its own (for example `cursio-dev/homebrew-tap`) and Homebrew reads it over the network, so in practice
  it is public. Creating it is the owner's decision. Until then `brew audit` and `brew install` have nothing to take the file from.
- **No release to download.** Cursio's repository is private, so the address in `url` answers 404 for everyone without access. Opening the
  repository is the owner's decision too.
- **The sum is zeros on purpose**, so that a draft that is installed by mistake stops at the checksum. To fill it in, once a release is public:
  put its tag and file name in `url` (Homebrew reads the version from that address; a `version` line is flagged as redundant), and take the
  sum from the first word of the release's `Cursio-VERSION-arm64.dmg.sha256`.
- **Never installed.** `brew install` of the draft was not run (it needs a tap, and it would put an app on the Mac), so three things are still
  unchecked: that Homebrew's own opening of this image works inside its build sandbox, that `test do` passes, and that the app opens with no
  wall in the way when Homebrew installed it. The last one is expected, because the download carries no mark. Check it on a clean Mac the day
  there is a tap.
- **No link in `~/Applications` from the formula itself.** Homebrew's sandbox lets `install` and `post_install` write only in temporary
  folders, its cache and logs, the formula's own folders, Homebrew's link folders and a few Xcode ones (`Library/Homebrew/sandbox.rb`, read in
  Homebrew 5.0.16), so the link is a command in `caveats`. Whether Launchpad and Spotlight find an app that is a link is not checked.
- **Not decided: the app's own update check on a Homebrew install.** The app does not know that it is in Homebrew's folders; an update that it
  applies itself would replace the app under Homebrew's feet, and `brew upgrade` would not know. Either the update check stays quiet for such an
  install, or the two are told apart. Nothing in `src/` was changed for this.

## What was checked (Homebrew 5.0.16, 2026-11-15)

- `ruby -c cursio.rb`: Syntax OK.
- `brew audit --formula cursio.rb`: stops with `Operation not permitted @ rb_sysopen - .../Library/Homebrew/vendor/bundle/ruby/3.4.0/.homebrew_vendor_version`
  (the audit wants to write into Homebrew's own folder, which the run was not allowed to do). Its source also disables the form with a path
  (`brew audit [path ...]`), and the form with a name needs a tap.
- Homebrew's own `Homebrew::FormulaAuditor` (strict, offline), loaded from the file's text with `brew ruby` and `Formulary.from_contents`: no
  problem. It does flag a redundant `version` line and a licence that is not an SPDX id, so it did look. It does not run the RuboCop cops
  (`brew style` needs gems that are not installed), so style and the presence of `test do` were read by eye, not run.
