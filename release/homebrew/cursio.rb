# DRAFT of a Homebrew formula for Cursio. There is no tap yet, so nothing here is published; README.md in this folder says what is and is not done.
#
# It is a formula and not a cask on purpose. Homebrew 5.0 disables the casks that Gatekeeper does not pass (September 2026), and Cursio has no Apple
# Developer ID yet. A formula's download is made by Homebrew's own curl, which puts no quarantine mark on what it writes, so the app that the formula
# installs opens with no wall in the way, as the app that release/install.sh installs does.
class Cursio < Formula
  desc "Terminal for coding agents (the Mac app)"
  homepage "https://github.com/cursio-dev/cursio"
  # The address and the sum are those of a release that is not public yet. When one is, take both from the release's own files (README.md, "The sum is zeros on purpose").
  url "https://github.com/cursio-dev/cursio/releases/download/v0.1.0-alpha.4/Cursio-0.1.0-alpha.4-arm64.dmg"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"
  license any_of: ["MIT", "Apache-2.0"]

  livecheck do
    url :stable
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: :sequoia

  # Homebrew opens a disk image itself (it mounts it, copies what is on it and lets go), so the folder that install runs in holds Cursio.app.
  def install
    prefix.install "Cursio.app"
  end

  # A formula may not write outside its own folders, so the link in ~/Applications is a command for the person to run, not a step of install.
  def caveats
    <<~EOS
      Cursio.app is in Homebrew's folders, with no link in ~/Applications. To open it:
        open "#{opt_prefix}/Cursio.app"
      To have a link in ~/Applications:
        mkdir -p ~/Applications && ln -sfn "#{opt_prefix}/Cursio.app" ~/Applications/Cursio.app
    EOS
  end

  test do
    assert_match "cursio #{version}", shell_output("#{prefix}/Cursio.app/Contents/MacOS/cursio --version")
  end
end
