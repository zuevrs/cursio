#!/bin/sh
# Weighs a cut: the program, the helper programs, the disk image and the crates it is made of, next to what the last cut weighed, and says aloud
# what grew by more than 5%.
#
#   release/sizes.sh Cursio.app Cursio-X.Y.Z-arm64.dmg [PREVIOUS]
#
# PREVIOUS is the text of the last cut's notes (a file, or `-` for what is piped in), which carries the line that this prints at its end. Nothing is kept
# anywhere else: the line is pasted into the notes of this cut (inside the comment it is printed in, which nobody reads on the page), and the next cut
# reads it from there. With no PREVIOUS, or one with no such line, the figures are printed and nothing is compared.
#
#   program   the program of the app, as it is shipped (stripped)
#   helpers   everything in Contents/Resources/remote: the programs that are put on another computer
#   image     the disk image
#   crates    the packages of Cargo.lock
#   linked    the crates, each with its version, that the program of this Mac needs (`cargo tree`), `-` where cargo cannot say
#
# Exit 0 when nothing grew by more than 5%, 3 when one did (the first line says which, and that it is to be said aloud), 2 for a bad call.
# SIZES_LOCK and SIZES_LINKED stand for Cargo.lock and the count of `linked` where a test cannot have the real ones.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
die() { echo "sizes.sh: $*" >&2; exit 2; }

app="${1:-}"
dmg="${2:-}"
previous="${3:-}"
[ -d "$app" ] && [ -f "$dmg" ] || die "usage: sizes.sh APP DMG [PREVIOUS]   (APP is the folder Cursio.app, DMG its image, PREVIOUS the notes of the last cut)"
program="$app/Contents/MacOS/cursio"
[ -f "$program" ] || die "$program is not there"

bytes() { wc -c < "$1" | tr -d ' '; }

helpers=0
if [ -d "$app/Contents/Resources/remote" ]; then
    for file in "$app"/Contents/Resources/remote/*; do
        [ -f "$file" ] || continue
        helpers=$((helpers + $(bytes "$file")))
    done
fi

lock="${SIZES_LOCK:-$here/../Cargo.lock}"
crates=-
[ ! -f "$lock" ] || crates=$(grep -c '^\[\[package\]\]' "$lock" || true)

linked() {
    command -v cargo > /dev/null 2>&1 || { echo -; return; }
    case "$(lipo -archs "$program" 2> /dev/null || true)" in
        x86_64) triple=x86_64-apple-darwin ;;
        *) triple=aarch64-apple-darwin ;;
    esac
    # A crate that cargo shows a second time ends in `(*)`: it is counted once, with its version.
    count=$(cd "$here/.." && cargo tree --locked --offline -e normal --prefix none --features native-browser --target "$triple" 2> /dev/null | sed -e 's/ (\*)$//' | sort -u | wc -l | tr -d ' ') || count=0
    if [ "${count:-0}" -gt 0 ]; then echo "$count"; else echo -; fi
}

now_program=$(bytes "$program")
now_image=$(bytes "$dmg")
now_linked="${SIZES_LINKED:-$(linked)}"

line="program=$now_program helpers=$helpers image=$now_image crates=$crates linked=$now_linked"

# What the last cut weighed: the last `Sizes:` line of its notes, in the comment that this prints it in or out of it.
was=""
if [ -n "$previous" ]; then
    if [ "$previous" = "-" ]; then notes=$(cat); else [ -f "$previous" ] || die "$previous is not a file"; notes=$(cat "$previous"); fi
    was=$(printf '%s\n' "$notes" | grep -o 'Sizes: program=.*' | tail -1 | sed -e 's/^Sizes: //' -e 's/ *-->.*$//' -e 's/`//g' || true)
fi

field() { printf '%s\n' "$1" | tr ' ' '\n' | sed -n "s/^$2=//p" | head -1; }

grew=""
report=""
for key in program helpers image crates linked; do
    now=$(field "$line" "$key")
    before=$(field "$was" "$key")
    case "$now$before" in *[!0-9]*|"") before="" ;; esac
    if [ -z "$before" ] || [ "$before" -eq 0 ]; then
        report="$report$(printf '%-9s %12s %12s' "$key" "${before:--}" "$now")
"
        continue
    fi
    delta=$((now - before))
    tenths=$((delta * 1000 / before))
    sign=""
    [ "$tenths" -lt 0 ] && sign="-" && tenths=$((0 - tenths))
    [ "$tenths" -gt 0 ] && [ -z "$sign" ] && sign="+"
    report="$report$(printf '%-9s %12s %12s %s%d.%d%%' "$key" "$before" "$now" "$sign" $((tenths / 10)) $((tenths % 10)))
"
    # More than 5% of what it was.
    if [ $((delta * 100)) -gt $((before * 5)) ]; then grew="$grew $key"; fi
done

if [ -n "$grew" ]; then
    echo "SIZE GREW MORE THAN 5% (${grew# }): say it aloud before this cut goes on, and say what made it grow."
fi
if [ -n "$was" ]; then
    printf '%-9s %12s %12s\n' "" "last cut" "this cut"
else
    echo "(no figures of the last cut were given: nothing is compared)"
fi
printf '%s' "$report"
echo
echo "Paste this line at the end of the notes of this cut, so that the next cut finds it:"
echo "<!-- Sizes: $line -->"
[ -z "$grew" ] || exit 3
