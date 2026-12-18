#!/bin/sh
# The cases of release/check_home.sh, each with a small app made of stand-in programs: files of printable text and zero bytes, the way a program
# is, that name the build account's home folder or do not. Nothing here builds anything or touches the network.
#
#   sh release/check_home_test.sh        prints one line for each case, and exits 1 when one went the wrong way
set -u

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/check-home.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

# The account that "built" the stand-ins. It has a dot and a plus in its name, which a pattern would read as more than the letters.
builder="$tmp/home.b+c"
mkdir -p "$builder"

pass() { total=$((total + 1)); printf '%-4s %s\n' ok "$1"; }
fail() { total=$((total + 1)); bad=$((bad + 1)); printf '%-4s %s\n' FAIL "$1"; }

# mkapp DIR: an app with the program and the two programs for Linux computers, none of which names the builder's folder. They do name what
# is close to it (another account's folder, the same letters with another character where the dot is) and the remapped library path.
mkapp() {
  rm -rf "$1"
  mkdir -p "$1/Contents/MacOS" "$1/Contents/Resources/remote"
  for program in "$1/Contents/MacOS/cursio" "$1/Contents/Resources/remote/cursio-linux-aarch64" "$1/Contents/Resources/remote/cursio-linux-x86_64"; do
    printf 'MZ\0\0panic at /cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tokio-1.0/src/lib.rs\0src/main.rs\0/Users/someone-else/.cargo/x\0%sX\0end\0' "$tmp/homeXb+c" >"$program"
  done
}

# want NAME RC OUT_NEEDLE [APP]: runs the check on APP (the default one) with the builder as $HOME, and looks at the status and at one needle of the output.
want() {
  name=$1 rc_wanted=$2 needle=$3 app=${4:-$tmp/app}
  out=$(HOME="$builder" sh "$here/check_home.sh" "$app" 2>&1)
  rc=$?
  if [ "$rc" != "$rc_wanted" ]; then
    fail "$name (status $rc, wanted $rc_wanted: $out)"
  elif [ -n "$needle" ] && ! printf '%s\n' "$out" | grep -qF -- "$needle"; then
    fail "$name (no '$needle' in: $out)"
  else
    pass "$name"
  fi
}

mkapp "$tmp/app"
want "1 an app that names no home folder is clean" 0 "cursio-linux-x86_64: clean"
out=$(HOME="$builder" sh "$here/check_home.sh" "$tmp/app" 2>&1)
case "$out" in *"::error::"*) fail "2 a clean app writes no error" ;; *) pass "2 a clean app writes no error" ;; esac

# A mention is found among zero bytes, counted with each one on a line of its own, and two on one line are two.
mkapp "$tmp/app"
printf 'MZ\0\0%s/.cargo/registry/src/a/lib.rs\0%s/.cargo/registry/src/b/lib.rs %s/x\0end\0' "$builder" "$builder" "$builder" >"$tmp/app/Contents/MacOS/cursio"
want "3 the program names the folder three times, two of them on one line: the check fails and says three" 1 " 3 times"
want "4 and it names the program" 1 "$tmp/app/Contents/MacOS/cursio names the home folder"
want "5 and it shows a path that it found" 1 "$builder/.cargo/registry/src/a/lib.rs"

# A program for Linux computers is a program too.
mkapp "$tmp/app"
printf 'ELF\0%s/.cargo/git/checkouts/x\0' "$builder" >"$tmp/app/Contents/Resources/remote/cursio-linux-x86_64"
want "6 a program for Linux computers that names it fails the check, and says which" 1 "cursio-linux-x86_64 names the home folder"
want "7 the program next to it is still read and is clean" 1 "cursio-linux-aarch64: clean"

# Things that are not there.
mkapp "$tmp/app"
rm "$tmp/app/Contents/MacOS/cursio"
want "8 an app with no program fails the check" 1 "cursio is not there"
mkapp "$tmp/app"
rm -rf "$tmp/app/Contents/Resources/remote"
want "9 an app without programs for Linux computers (a build with CURSIO_LINUX=0) is read as far as it goes" 0 "cursio: clean"

# What it is told.
mkapp "$tmp/app"
HOME="" sh "$here/check_home.sh" "$tmp/app" >/dev/null 2>&1
[ $? = 2 ] && pass "10 no home folder: refused (usage, 2)" || fail "10 no home folder: refused (usage, 2)"
HOME="/" sh "$here/check_home.sh" "$tmp/app" >/dev/null 2>&1
[ $? = 2 ] && pass "11 a home folder that is the root: refused" || fail "11 a home folder that is the root: refused"
HOME="$builder" sh "$here/check_home.sh" >/dev/null 2>&1
[ $? = 2 ] && pass "12 no app: refused" || fail "12 no app: refused"
HOME="$builder" sh "$here/check_home.sh" "$tmp/no-such-app" >/dev/null 2>&1
[ $? = 2 ] && pass "13 an app that is not a folder: refused" || fail "13 an app that is not a folder: refused"

# The two places that ship it say it.
grep -qF 'release/check_home.sh' "$here/../.github/workflows/release.yml" && pass "14 release.yml runs it" || fail "14 release.yml does not run release/check_home.sh"
grep -qF 'release/check_home.sh' "$here/../docs/RELEASE.md" && pass "15 docs/RELEASE.md names it" || fail "15 docs/RELEASE.md does not name release/check_home.sh"

# The speech program of an app that a person builds for themselves (CURSIO_SPEECH_PROGRAM) stands in a folder of its own, Contents/MacOS/speech, beside the program of Cursio. It is built apart from
# cargo, so nothing but this look keeps the builder's folder out of it, and the approved one names that folder 24 times. A stand-in, as the others are, with the paths of a build in it.
speech="$tmp/app/Contents/MacOS/speech"
mkapp "$tmp/app"
mkdir "$speech"
printf 'Mach-O\0\0panic at /cargo/registry/src/index.crates.io-1949cf8c6b5b557f/ggml/src/ggml.c\0/Users/someone-else/Projects/x\0%sX\0end\0' "$tmp/homeXb+c" >"$speech/transcribe-cli"
want "16 an app whose speech program names no home folder is clean, and the program is read" 0 "speech/transcribe-cli: clean"
printf 'Mach-O\0\0%s/Projects/transcribe.cpp/src/main.cpp\0%s/Projects/transcribe.cpp/ggml/src/ggml.c\0end\0' "$builder" "$builder" >"$speech/transcribe-cli"
want "17 a speech program that names the builder's folder fails the check, and says which" 1 "speech/transcribe-cli names the home folder"
want "18 and says how many times" 1 " 2 times"
want "19 and shows a path that it found" 1 "$builder/Projects/transcribe.cpp/src/main.cpp"
want "20 the program of Cursio next to it is still read and is clean" 1 "Contents/MacOS/cursio: clean"
want "21 and so are the programs for Linux computers" 1 "cursio-linux-x86_64: clean"
mkapp "$tmp/app"
mkdir "$speech"
printf 'Mach-O\0\0end\0' >"$speech/transcribe-cli"
printf '\0\0%s/Projects/x\0' "$builder" >"$speech/._transcribe-cli"
want "22 a file of that folder whose name begins with a dot is read too" 1 "speech/._transcribe-cli names the home folder"
want "23 and the program beside it is clean" 1 "speech/transcribe-cli: clean"
rm "$speech/._transcribe-cli"
ln -s "$tmp/no-such-program" "$speech/transcribe-cli.link"
want "24 a link in that folder that leads nowhere fails the check" 1 "transcribe-cli.link is not there"
rm "$speech/transcribe-cli.link"
want "25 the same app with nothing else in the folder is clean" 0 "speech/transcribe-cli: clean"
mkapp "$tmp/app"
mkdir "$speech"
want "26 a folder of the speech program with nothing in it is read as far as it goes" 0 "cursio: clean"
mkapp "$tmp/app"
printf 'MZ\0\0%s/.cargo/x\0' "$builder" >"$tmp/app/Contents/MacOS/cursio"
mkdir "$speech"
printf 'Mach-O\0\0end\0' >"$speech/transcribe-cli"
want "27 a speech program that is clean does not make the program of Cursio clean" 1 "Contents/MacOS/cursio names the home folder"

echo "check_home_test: $total checks, $bad failed"
[ "$bad" = 0 ]
