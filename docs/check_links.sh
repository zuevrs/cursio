#!/bin/sh
# Checks the links and the pictures of the pages: README.md and NOTICES.md at the top, and every .md file under docs/.
#
#   sh docs/check_links.sh [ROOT]      ROOT is the folder of the repository (default: the one above this file)
#
# What it looks at, and says line by line ("file:line: what is wrong") before it exits 1:
#   - a link or a picture, in Markdown ](...) or in HTML (src, srcset, href), to a file or folder that is not there;
#   - a link to a place in a page (page.md#place, or #place) that no heading of that page makes. The names of places are
#     the ones GitHub makes: lower case, punctuation taken out, spaces as hyphens, a second heading of the same words
#     gets -1, a third -2. A heading with a symbol in it (not a letter, digit, space, hyphen or underscore) is not
#     understood, so a link to it is said to be missing: keep symbols out of headings that are linked to;
#   - the pictures in docs/img: a file that is not a PNG, one over 300 KiB, all of them together over 2 MiB, one that is
#     blank (under 2 bytes for each 100 pixels: a flat picture packs to almost nothing, a screen to ten times as much),
#     one that has the same bytes as another, and one that no page shows.
# Code is not read: a link inside a fenced block or between backticks is only text. Links that begin with a scheme
# (https:, mailto:) are counted and NOT followed, because this has no network. Needs only sh, find, awk, sort, wc, cksum
# and file (when docs/img has pictures). docs/check_links_test.sh holds the cases.
#
# The limits can be moved for a trial: CHECK_LINKS_MAX_EACH and CHECK_LINKS_MAX_TOTAL (bytes).
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "${1:-$here/..}" && pwd)
max_each=${CHECK_LINKS_MAX_EACH:-307200}
max_total=${CHECK_LINKS_MAX_TOTAL:-2097152}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/check-links.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

cd "$root"
# Everything that is in the repository, so that a link is looked up and never asks the disk.
find . \( -name .git -o -name target -o -name node_modules \) -prune -o -print > "$tmp/all.txt"
awk '/^\.\/[^\/]*\.md$/ { print substr($0, 3) } /^\.\/docs\/.*\.md$/ { print substr($0, 3) }' "$tmp/all.txt" | sort > "$tmp/pages.txt"
: > "$tmp/sizes.txt"
: > "$tmp/kinds.txt"
: > "$tmp/sums.txt"
if [ -d docs/img ]; then
    command -v file > /dev/null 2>&1 || { echo "check_links.sh needs file(1) to read the size of a picture" >&2; exit 2; }
    find docs/img -type f -exec wc -c {} + > "$tmp/sizes.txt"
    find docs/img -type f -exec file {} + > "$tmp/kinds.txt"
    find docs/img -type f -exec cksum {} + > "$tmp/sums.txt"
fi

cat > "$tmp/check.awk" <<'AWK'
# The slug of a heading: what GitHub makes of its words.
function slug(text,    s) {
    s = tolower(text)
    gsub(/\\/, "", s)
    gsub(/[]!"#$%&'()*+,.\/:;<=>?@^`{|}~[]/, "", s)
    gsub(/ /, "-", s)
    return s
}
# A heading's words without the targets of its links: [words](target) is words.
function unlink(s,    t) {
    while (match(s, /\[[^]]*\]\([^)]*\)/)) {
        t = substr(s, RSTART + 1, RLENGTH)
        sub(/\].*$/, "", t)
        s = substr(s, 1, RSTART - 1) t substr(s, RSTART + RLENGTH)
    }
    return s
}
function anchor_of(page, s,    k) {
    k = seen[page SUBSEP s]++
    anchor[page SUBSEP (k == 0 ? s : s "-" k)] = 1
}
function problem(where, what) {
    bad++
    print where ": " what > problems
}
function note_link(page, ln, target, image) {
    nl++
    lpage[nl] = page; lline[nl] = ln; ltarget[nl] = target; limage[nl] = image
}
# Every link and picture of one line of text that has no code in it.
function scan(page, ln, line,    rest, pos, tail, end, t, before, image, attr, name, val, n, parts, k, first) {
    rest = line
    while ((pos = index(rest, "](")) > 0) {
        before = substr(rest, 1, pos - 1)
        tail = substr(rest, pos + 2)
        if (substr(tail, 1, 1) == "<") { end = index(tail, ">"); t = substr(tail, 2, end - 2) }
        else { end = index(tail, ")"); t = substr(tail, 1, end - 1); sub(/[ \t].*$/, "", t) }
        image = 0
        if (match(before, /\[[^[]*$/) && RSTART > 1 && substr(before, RSTART - 1, 1) == "!") image = 1
        if (end == 0) { problem(page ":" ln, "a link that is not closed"); break }
        note_link(page, ln, t, image)
        rest = substr(tail, end + 1)
    }
    rest = line
    while (match(rest, /(src|srcset|href)=("[^"]*"|'[^']*')/)) {
        attr = substr(rest, RSTART, RLENGTH)
        rest = substr(rest, RSTART + RLENGTH)
        name = attr; sub(/=.*$/, "", name)
        val = attr; sub(/^[a-z]*=/, "", val); val = substr(val, 2, length(val) - 2)
        if (name == "srcset") {
            n = split(val, parts, ",")
            for (k = 1; k <= n; k++) { split(parts[k], first, " "); if (first[1] != "") note_link(page, ln, first[1], 1) }
        } else note_link(page, ln, val, name == "src")
    }
    rest = line
    while (match(rest, /(id|name)=("[^"]*"|'[^']*')/)) {
        attr = substr(rest, RSTART, RLENGTH)
        rest = substr(rest, RSTART + RLENGTH)
        val = attr; sub(/^[a-z]*=/, "", val); val = substr(val, 2, length(val) - 2)
        anchor[page SUBSEP val] = 1
    }
}
function read_page(page,    raw, ln, fence, mark, dummy, title, text) {
    fence = ""; ln = 0
    while ((getline raw < page) > 0) {
        ln++
        if (match(raw, /^ *(```|~~~)/)) {
            mark = substr(raw, RLENGTH - 2, 3)
            if (fence == "") fence = mark
            else if (mark == fence) fence = ""
            continue
        }
        if (fence != "") continue
        if (match(raw, /^#+ /) && RLENGTH <= 7) {
            title = substr(raw, RLENGTH + 1)
            sub(/ +#+ *$/, "", title)
            sub(/ +$/, "", title)
            anchor_of(page, slug(unlink(title)))
            nheadings++
        }
        text = raw
        while (match(text, /`[^`]*`/)) text = substr(text, 1, RSTART - 1) " " substr(text, RSTART + RLENGTH)
        scan(page, ln, text)
    }
    close(page)
}
# The path of a link as the repository names it: from the page's folder, with . and .. folded away.
function normalize(dir, p,    full, n, parts, i, m, out, s) {
    if (substr(p, 1, 1) == "/") full = substr(p, 2)
    else full = (dir == "" ? p : dir "/" p)
    n = split(full, parts, "/"); m = 0
    for (i = 1; i <= n; i++) {
        if (parts[i] == "" || parts[i] == ".") continue
        if (parts[i] == "..") { if (m == 0) return "\001outside"; m--; continue }
        out[++m] = parts[i]
    }
    s = ""
    for (i = 1; i <= m; i++) s = s (i > 1 ? "/" : "") out[i]
    return s
}
function resolve(    i, page, t, h, p, frag, dir, full, q, where) {
    for (i = 1; i <= nl; i++) {
        page = lpage[i]; t = ltarget[i]; where = page ":" lline[i]
        if (t == "") { problem(where, "a link with no target"); continue }
        if (t ~ /^[A-Za-z][A-Za-z0-9+.-]*:/ || t ~ /^\/\//) { nexternal++; continue }
        frag = ""; p = t
        h = index(t, "#")
        if (h > 0) { p = substr(t, 1, h - 1); frag = substr(t, h + 1) }
        q = index(p, "?")
        if (q > 0) p = substr(p, 1, q - 1)
        nlinks++
        if (p == "") full = page
        else {
            dir = page
            if (!sub(/\/[^\/]*$/, "", dir)) dir = ""
            full = normalize(dir, p)
            if (full == "\001outside") { problem(where, "link to " t ": goes out of the repository"); continue }
            if (full != "" && !(full in exists)) { problem(where, "link to " t ": there is no " full); continue }
            referenced[full] = 1
        }
        if (frag != "") {
            if (full in ispage) {
                nplaces++
                if (!((full SUBSEP frag) in anchor)) problem(where, "link to " t ": " full " has no heading that makes #" frag)
            } else if (full ~ /\.md$/) nunseen++
        }
    }
}
function pictures(    p, key, total, kind, n, parts, rest) {
    while ((getline line < sizes) > 0) {
        p = line; sub(/^ *[0-9]+ /, "", p)
        split(line, parts, " ")
        if (p in exists) size[p] = parts[1] + 0
    }
    while ((getline line < kinds) > 0) {
        n = index(line, ":")
        p = substr(line, 1, n - 1); rest = substr(line, n + 1)
        if (match(rest, /PNG image data, [0-9]+ x [0-9]+/)) {
            kind = substr(rest, RSTART, RLENGTH); sub(/^PNG image data, /, "", kind)
            split(kind, parts, " x ")
            ispng[p] = 1; width[p] = parts[1] + 0; height[p] = parts[2] + 0
        }
    }
    while ((getline line < sums) > 0) {
        split(line, parts, " ")
        p = line; sub(/^[0-9]+ [0-9]+ /, "", p)
        key = parts[1] " " parts[2]
        if (key in firstwith) twin[p] = firstwith[key]
        else firstwith[key] = p
    }
    total = 0
    for (p in size) {
        npictures++
        total += size[p]
        if (p ~ /\.png$/ && !(p in ispng)) problem(p, "is not a PNG")
        if (size[p] > maxeach) problem(p, "is " size[p] " bytes, more than " maxeach " for one picture")
        if ((p in ispng) && width[p] * height[p] > 0 && size[p] * 100 < 2 * width[p] * height[p])
            problem(p, "looks blank: " size[p] " bytes for " width[p] " x " height[p] " pixels")
        if (p in twin) problem(p, "has the same bytes as " twin[p])
        if (!(p in referenced)) problem(p, "is shown by no page")
    }
    if (total > maxtotal) problem("docs/img", "the pictures are " total " bytes together, more than " maxtotal)
}
BEGIN {
    while ((getline line < all) > 0) { sub(/^\.\//, "", line); if (line != "" && line != ".") exists[line] = 1 }
    close(all)
    while ((getline line < pagelist) > 0) { np++; pages[np] = line; ispage[line] = 1 }
    close(pagelist)
    for (i = 1; i <= np; i++) read_page(pages[i])
    resolve()
    pictures()
    close(problems)
    printf "%d pages, %d links followed, %d links to a place in a page, %d to other sites not followed, %d pictures", np, nlinks, nplaces, nexternal, npictures
    if (nunseen > 0) printf ", %d places in pages that are not read", nunseen
    printf "\n"
    exit (bad > 0 ? 1 : 0)
}
AWK

status=0
summary=$(awk -v all="$tmp/all.txt" -v pagelist="$tmp/pages.txt" -v sizes="$tmp/sizes.txt" -v kinds="$tmp/kinds.txt" \
    -v sums="$tmp/sums.txt" -v problems="$tmp/problems.txt" -v maxeach="$max_each" -v maxtotal="$max_total" \
    -f "$tmp/check.awk") || status=$?
if [ -s "$tmp/problems.txt" ]; then
    sort "$tmp/problems.txt"
    echo "$(wc -l < "$tmp/problems.txt" | tr -d ' ') problems; $summary"
    exit 1
fi
if [ "$status" -ne 0 ]; then
    echo "check_links.sh: the check itself failed (awk exited with $status)" >&2
    exit 2
fi
echo "$summary: all as they should be"
