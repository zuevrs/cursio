#!/bin/sh
# The picture that the repository's page shows when its address is shared (GitHub's "social preview") is a PNG of
# 1280 by 640 pixels and under 1 MB. This reads docs/img/social-preview.png and needs only sh, od, awk and wc.
#
#   sh launch/check_preview.sh
#
# It says every fault it finds and ends 1 if there was one.
cd "$(dirname "$0")/.." || exit 2
file=docs/img/social-preview.png
fail=0
say() { echo "check_preview: $*"; fail=1; }

if [ ! -f "$file" ]; then
  say "$file is not there"
  exit 1
fi

# A PNG begins with eight fixed bytes, and its first chunk, IHDR, holds the width and the height as two 32-bit numbers
# from byte 16 on.
magic=$(od -An -tx1 -N8 "$file" | tr -d ' \n')
[ "$magic" = "89504e470d0a1a0a" ] || say "$file is not a PNG"
set -- $(od -An -tu1 -j16 -N8 "$file")
width=$(( $1 * 16777216 + $2 * 65536 + $3 * 256 + $4 ))
height=$(( $5 * 16777216 + $6 * 65536 + $7 * 256 + $8 ))
[ "$width" = 1280 ] && [ "$height" = 640 ] || say "$file is ${width}x${height}: GitHub wants 1280x640"

size=$(wc -c < "$file" | tr -d ' ')
[ "$size" -lt 1000000 ] || say "$file is $size bytes: GitHub takes under 1 MB"
[ "$size" -gt 5000 ] || say "$file is $size bytes: it is nearly empty"

[ "$fail" = 0 ] && echo "check_preview: PASS ($width x $height, $size bytes)"
exit "$fail"
