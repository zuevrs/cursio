#!/bin/sh
# The cases of docs/check_links.sh, each with a small repository of pages and pictures made for it, and at the end
# the pages and pictures of this repository.
#
#   sh docs/check_links_test.sh        prints one line for each case, and exits 1 when one went the wrong way
#
# Each case starts a dozen small programs. CHECK_LINKS_TEST_PAUSE=0.3 waits that many seconds after each case, for a
# computer that does not like a burst of new processes.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/check-links-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
repo="$tmp/repo"
bad=0
total=0
# The limits for pictures that a case sets for the checker (empty: the checker's own). They are set and cleared as plain
# variables because, in sh, VAR=value before a function stays set after it.
LIMIT_EACH=
LIMIT_TOTAL=

fresh() { rm -rf "$repo"; mkdir -p "$repo/docs/img"; }

# page PATH       the text of the page comes on standard input
page() { mkdir -p "$(dirname "$repo/$1")"; cat > "$repo/$1"; }

# octal4 N        the four bytes of N, as printf wants them written
octal4() { printf '\\%03o\\%03o\\%03o\\%03o' $(($1 / 16777216 % 256)) $(($1 / 65536 % 256)) $(($1 / 256 % 256)) $(($1 % 256)); }

# png FILE WIDTH HEIGHT BYTES       a file that file(1) takes for a PNG of that many pixels, padded to that many bytes
png() {
    out=$repo/$1
    printf '\211PNG\r\n\032\n\000\000\000\015IHDR' > "$out"
    printf "$(octal4 "$2")$(octal4 "$3")"'\010\002\000\000\000\000\000\000\000' >> "$out"
    head -c "$(($4 - $(wc -c < "$out")))" /dev/urandom >> "$out"
}

# check WANT_STATUS WANT_TEXT       runs the check on the repository that was made, and sets got and out
check() {
    if out=$(env ${LIMIT_EACH:+CHECK_LINKS_MAX_EACH=$LIMIT_EACH} ${LIMIT_TOTAL:+CHECK_LINKS_MAX_TOTAL=$LIMIT_TOTAL} sh "$here/check_links.sh" "$repo" 2>&1); then got=0; else got=$?; fi
}

# verdict NAME WANT_STATUS WANT_TEXT
verdict() {
    name=$1 want=$2 text=$3
    total=$((total + 1))
    if [ "$got" = "$want" ] && printf '%s\n' "$out" | grep -qF -e "$text"; then
        printf '%-4s %s\n' ok "$name"
    else
        printf '%-4s %s (wanted status %s with "%s", got %s: %s)\n' FAIL "$name" "$want" "$text" "$got" "$out"
        bad=$((bad + 1))
    fi
}

# try NAME WANT_STATUS WANT_TEXT        (the repository is made before it, by fresh, page and png)
try() { check; verdict "$@"; [ -z "${CHECK_LINKS_TEST_PAUSE:-}" ] || sleep "$CHECK_LINKS_TEST_PAUSE"; }

fresh
page README.md <<'EOF'
# Title
The [guide](docs/GUIDE.md#second-part), [this page](#title), [a folder](docs/) and [a site](https://example.invalid/none).
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/a.png">
  <img alt="a" src="docs/img/a.png">
</picture>
EOF
page docs/GUIDE.md <<'EOF'
# Guide

## Second part
EOF
png docs/img/a.png 100 100 5000
try "1 links, places in pages and a picture that are all there" 0 "all as they should be"

fresh
page README.md <<'EOF'
# Title
[gone](docs/NOPE.md)
EOF
try "2 a link to a file that is not there" 1 "README.md:2: link to docs/NOPE.md: there is no docs/NOPE.md"

fresh
page README.md <<'EOF'
# Title
[place](docs/GUIDE.md#missing)
EOF
page docs/GUIDE.md <<'EOF'
# Guide
EOF
try "3 a place that the other page has no heading for" 1 "has no heading that makes #missing"

fresh
page README.md <<'EOF'
# Title
[place](#nothing-here)
EOF
try "4 a place in the same page that has no heading" 1 "README.md:2: link to #nothing-here"

fresh
page README.md <<'EOF'
# Title
Between backticks `[x](nothing.md)` is text, and so is a fenced block:

```md
[y](also-nothing.md#place)
<img src="docs/img/none.png">
```
EOF
try "5 a link in code is only text" 0 "all as they should be"

fresh
page README.md <<'EOF'
# Title
<picture>
  <source srcset="docs/img/gone.png">
  <img alt="a" src="docs/img/gone.png">
</picture>
EOF
try "6 a picture in HTML that is not there" 1 "there is no docs/img/gone.png"

fresh
page README.md <<'EOF'
# Title
![alt text](docs/img/gone.png "a title")
EOF
try "7 a picture in Markdown that is not there" 1 "README.md:2: link to docs/img/gone.png"

fresh
page README.md <<'EOF'
# Title
![a](docs/img/a.png) ![b](docs/img/b.png)
EOF
png docs/img/a.png 100 100 5000
cp "$repo/docs/img/a.png" "$repo/docs/img/b.png"
try "8 two pictures with the same bytes" 1 "has the same bytes as"

fresh
page README.md <<'EOF'
# Title
![a](docs/img/a.png)
EOF
png docs/img/a.png 1000 1000 3000
try "9 a blank picture" 1 "looks blank: 3000 bytes for 1000 x 1000 pixels"

fresh
page README.md <<'EOF'
# Title
![a](docs/img/a.png)
EOF
png docs/img/a.png 100 100 5000
LIMIT_EACH=3000
try "10 a picture over the limit for one" 1 "is 5000 bytes, more than 3000 for one picture"
LIMIT_EACH=5000
try "11 a picture just at the limit" 0 "all as they should be"
LIMIT_EACH=

fresh
page README.md <<'EOF'
# Title
![a](docs/img/a.png) ![b](docs/img/b.png)
EOF
png docs/img/a.png 100 100 5000
png docs/img/b.png 100 100 5000
LIMIT_TOTAL=8000
try "12 pictures over the limit together" 1 "10000 bytes together, more than 8000"
LIMIT_TOTAL=

fresh
page README.md <<'EOF'
# Title
![a](docs/img/a.png)
EOF
printf 'this is text, not a picture\n' > "$repo/docs/img/a.png"
try "13 a picture that is not a PNG" 1 "docs/img/a.png: is not a PNG"

fresh
page README.md <<'EOF'
# Title
no picture here
EOF
png docs/img/a.png 100 100 5000
try "14 a picture that no page shows" 1 "docs/img/a.png: is shown by no page"

fresh
page README.md <<'EOF'
# Title
[a](docs/GUIDE.md#6-what-leaves-your-mac) [b](docs/GUIDE.md#cursio-doctor-in-short) [c](docs/GUIDE.md#same) [d](docs/GUIDE.md#same-1)
[e](docs/GUIDE.md#a-link-text-here) [f](docs/GUIDE.md#snake_case-and-more)
EOF
page docs/GUIDE.md <<'EOF'
# Guide

## 6. What leaves your Mac

## `cursio doctor`, in short

## Same

## Same

## A [link](GUIDE.md) text here

## snake_case and more
EOF
try "15 the names of places: a number and a dot, code, a repeat, a link, an underscore" 0 "all as they should be"

fresh
page README.md <<'EOF'
# Title
EOF
page docs/GUIDE.md <<'EOF'
# Guide

## A [link](nowhere.md) in a heading
EOF
try "16 a link in a heading is checked too" 1 "docs/GUIDE.md:3: link to nowhere.md: there is no docs/nowhere.md"

fresh
page README.md <<'EOF'
# Title
[c](docs/GUIDE.md#same-2)
EOF
page docs/GUIDE.md <<'EOF'
## Same

## Same
EOF
try "17 a third heading of the same words is not there when there are two" 1 "has no heading that makes #same-2"

fresh
page README.md <<'EOF'
# Title
[out](../outside.md)
EOF
try "18 a link that goes out of the repository" 1 "goes out of the repository"

fresh
page README.md <<'EOF'
# Title
<a id="here">x</a> [back](#here) [no](#there)
EOF
try "19 an id in HTML is a place, and a place that is not one is not" 1 "README.md:2: link to #there"

# The pages and pictures of this repository.
total=$((total + 1))
if out=$(sh "$here/check_links.sh" 2>&1); then
    printf '%-4s %s\n' ok "20 the pages and pictures of this repository: $out"
else
    printf '%-4s %s\n%s\n' FAIL "20 the pages and pictures of this repository" "$out"
    bad=$((bad + 1))
fi

echo "$((total - bad)) of $total cases went as drawn"
[ "$bad" -eq 0 ]
