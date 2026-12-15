#!/bin/sh
# The face of the repository, as it was drawn on 2026-12-02 (his ask: «актуальным красивым» like the READMEs of other agent apps, after
# his A882, «в ридми мусор из гифок»): the mark, the headline, one sentence, the badges of the release, the links, one picture of the window,
# the install part, what it does in short parts with the window's own pictures, and what stays on the Mac. This pins that, so that a later edit does
# not bring a GIF, a table or a long page back. It reads README.md and docs/WINDOWS.md and needs only sh, grep, awk, sed and perl.
#
#   sh launch/check_readme.sh
#
# It says every fault it finds and ends 1 if there was one. GIFs are not deleted: they stay in docs/img/gif, and the
# Pictures part of CONTRIBUTING.md links the ones that no page shows.
cd "$(dirname "$0")/.." || exit 2
readme=README.md
fail=0
say() { echo "check_readme: $*"; fail=1; }

# The first screen: the mark, the title, then the headline of the website. The title is the first heading; it is no longer line 1, the mark stands above it.
# MENDED to the new fact (the owner's order of 2026-12-15): the headline is again "Run every coding agent side by side." The line of 2026-12-14, "From the first message to the merged pull
# request, in one window.", put the pull request first, and what the app is for is the agents side by side, each in its Thread and its terminal, with the pull request a small part.
title=$(grep -n '^# ' "$readme" | head -n 1)
[ "${title#*:}" = "# Cursio" ] || say "the first heading is not '# Cursio'"
sed -n "$(( ${title%%:*} + 1 )),$(( ${title%%:*} + 4 ))p" "$readme" | grep -qF 'Run every coding agent side by side.' || say "the headline 'Run every coding agent side by side.' is not under the title"

# No GIF and no table. Badges are allowed now (the release, the Mac, Windows, the licence), and they name this repository only.
grep -qiE '\.gif' "$readme" && say "README.md names a GIF: the first page shows stills, and the GIFs stay in docs/img/gif"
grep -qiE '<table' "$readme" && say "README.md has a table"
grep -qE '^\|' "$readme" && say "README.md has a table row"
grep -oE 'https://img\.shields\.io/github/[^")]*' "$readme" | grep -qvF '/zuevrs/cursio' && say "a badge names a repository that is not zuevrs/cursio"

# At most four sections, and 'What stays on your Mac' besides them, last.
others=$(grep '^## ' "$readme" | grep -vc '^## What stays on your Mac$')
[ "$others" -le 4 ] || say "README.md has $others sections besides 'What stays on your Mac' (at most 4)"
[ "$(grep '^## ' "$readme" | tail -n 1)" = "## What stays on your Mac" ] || say "'## What stays on your Mac' is not the last section"
grep -q '^## Install$' "$readme" || say "there is no '## Install' section"

# The install line, on a line of its own, once something serves it; and the disk image said in plain words.
# MENDED to the new fact (b2218, then the image that holds the app and the link to Applications): the head of release/install.sh says that nothing serves cursio.dev/install.sh yet, and while it says so the
# README gives no address that answers nothing and does not name the installer either: it carries no instruction and sends a person to the disk image on the Releases page
# (`docs_tests::install_line_tests` holds the same for the README and docs/INSTALL.md). The line goes back on a line of its own when something serves it and the head stops saying so.
if grep -qF 'nothing serves it yet' release/install.sh; then
  ! grep -qF 'cursio.dev/install.sh' "$readme" || say "the README gives the address cursio.dev/install.sh, and release/install.sh says that nothing serves it yet"
  ! grep -qF 'install.sh' "$readme" || say "the README names the installer: it carries no instruction, and the way in is the disk image on the Releases page"
else
  grep -qxF 'curl -fsSL https://cursio.dev/install.sh | sh' "$readme" || say "the install line 'curl -fsSL https://cursio.dev/install.sh | sh' is not on a line of its own"
fi
grep -qF 'releases' "$readme" || say "the disk image on Releases is not named"
# The release number and the licence stand in the same sentence.
grep -iE 'alpha' "$readme" | grep -qiE 'licen[cs]e' || say "the release number and the licence are not said in one sentence"

# The guide, the reference and the website are linked.
for door in 'docs/GUIDE.md' 'docs/REFERENCE.md' 'https://cursio.dev)'; do
  grep -qF "$door" "$readme" || say "README.md does not link $door"
done

# The first screen (before the first section) has the mark, the two download buttons (pictures of their own) and one picture of the window, and nothing else. Mended to the new fact: the
# buttons were added after the script said two. The parts below it are not counted: a part shows as many
# of the window's own pictures as it has things to show, and a limit on them would pin how the page looks and not what it says.
awk '
  /^## / { part = $0 }
  { n = gsub(/<img /, "&"); if (n) count[part] += n }
  END {
    if (count[""] != 4) { print "check_readme: the first screen has " count[""] + 0 " pictures (four wanted: the mark, the two download buttons and the window)"; bad = 1 }
    exit bad
  }' "$readme" || fail=1

# The video goes where the marker is.
[ "$(grep -c '<!-- launch-video -->' "$readme")" = 1 ] || say "the marker <!-- launch-video --> must stand once, where the video goes"

# The address is the repository's own, and the page is plain: no emoji. The centred block of the first screen is allowed (the one block of HTML), and nothing else is centred.
# The old owner's name is joined here from two pieces, so that a search of a new text for it finds nothing.
old="cursio""-dev"
grep -qF "$old" "$readme" && say "README.md names $old: the repository is zuevrs/cursio"
perl -CSD -ne 'if (/[\x{1F000}-\x{1FFFF}\x{2600}-\x{27BF}]/) { $bad = 1 } END { exit $bad }' "$readme" || say "README.md has an emoji"
[ "$(grep -ciE '<center|align="center"|<p align|<div align' "$readme")" -le 1 ] || say "README.md centres more than the one block of its first screen"

# No other product is named: what is said of cmux, Orca and T3 Code is the evidence for a comparison elsewhere, never this page.
grep -qiwE 'cmux|orca|t3 code' "$readme" && say "README.md names another product: a comparison is not on this page"

# The Windows steps are the person's page, the Windows part of the install guide on the website; docs/WINDOWS.md is for whoever writes the code. The README keeps one sentence and a link to the guide.
grep -q 'cursio-launch.exe' "$readme" && say "the steps for Windows are still in README.md: they are on the install guide of the website"
grep -q '^## What does not work yet$' docs/WINDOWS.md || say "docs/WINDOWS.md has no '## What does not work yet'"
grep -qF 'https://cursio.dev/install/#windows' "$readme" || say "README.md has no link to the Windows part of the install guide"
grep -qF 'docs/WINDOWS.md' "$readme" && say "README.md links docs/WINDOWS.md, which is for whoever writes the code"

# The GIFs are kept.
[ "$(find docs/img/gif -name '*.gif' | wc -l)" -ge 6 ] || say "a GIF of docs/img/gif is gone (they stay)"

# The About box of the repository says what the README says: its description is the README's sentence (the first
# line after the headline), and GitHub takes at most 350 characters.
settings=launch/GITHUB_SETTINGS.md
if [ -f "$settings" ]; then
  sentence=$(awk 'found && NF { print; exit } /^\*\*Run every coding agent side by side\.\*\*$/ { found = 1 }' "$readme")
  description=$(awk '/^\*\*Description\*\*/ { want = 1; next } want && /^```/ { if (inside) exit; inside = 1; next } want && inside { print }' "$settings")
  [ -n "$description" ] || say "$settings has no description block under '**Description**'"
  [ "$description" = "$sentence" ] || say "$settings: the description is not the README's sentence"
  [ "${#description}" -le 350 ] || say "$settings: the description is longer than the 350 characters that GitHub allows"
else
  say "$settings is not there"
fi

[ "$fail" = 0 ] && echo "check_readme: PASS"
exit "$fail"
