"""Reads and writes PNG files with nothing but the standard library.

The picture behind the icons of the disk image is drawn by a developer's tool that must run on any Mac that has `python3`, with no
Pillow and no numpy, so the two small things it needs from an image library are here: a reader (to take the creature's art and the
app icon as pixels) and a writer (to put the result in a file that Finder reads).

`read(path)` gives `(width, height, rgba)`: `rgba` is `bytes`, four bytes for each pixel, rows from the top. Every non-interlaced
PNG of 8 or 16 bits per channel is understood, in grey, grey with alpha, palette, RGB and RGBA.
`write(path, width, height, rows, channels, dpi)` writes 8 bits per channel; `channels` is 3 or 4; `dpi` is stored in the file (the
size of the picture in points is its pixels over its dpi times 72, which is what makes a 1320 x 800 file a 660 x 400 point picture).
"""
import struct
import zlib

SIGNATURE = b"\x89PNG\r\n\x1a\n"


def _chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)


def encode(width, height, rows, channels=3, dpi=72):
    """The bytes of a PNG of 8 bits per channel from `rows` (a list of `height` byte strings of `width * channels` bytes)."""
    if channels not in (3, 4):
        raise ValueError("channels is 3 or 4")
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2 if channels == 3 else 6, 0, 0, 0)
    per_metre = int(round(dpi / 0.0254))
    phys = struct.pack(">IIB", per_metre, per_metre, 1)
    # Filter 2 (the row above) turns the soft gradients of a picture into runs of small numbers, which zlib packs far better than the raw rows.
    raw = bytearray()
    previous = bytes(width * channels)
    for row in rows:
        if len(row) != width * channels:
            raise ValueError("a row is not width * channels bytes")
        raw.append(2)
        raw.extend(bytes((a - b) & 255 for a, b in zip(row, previous)))
        previous = row
    return SIGNATURE + _chunk(b"IHDR", ihdr) + _chunk(b"pHYs", phys) + _chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + _chunk(b"IEND", b"")


def write(path, width, height, rows, channels=3, dpi=72):
    """Writes `rows` as a PNG file (see `encode`)."""
    data = encode(width, height, rows, channels, dpi)
    with open(path, "wb") as handle:
        handle.write(data)


def info(path):
    """`(width, height, bit_depth, colour_type)` from the header of a PNG; colour type 2 is RGB and 6 is RGB with alpha."""
    with open(path, "rb") as handle:
        head = handle.read(33)
    if head[:8] != SIGNATURE or head[12:16] != b"IHDR":
        raise ValueError("not a PNG file")
    width, height, depth, kind = struct.unpack(">IIBB", head[16:26])
    return width, height, depth, kind


def dpi_of(path):
    """The dpi stored in a PNG (the pHYs chunk), or None when it has none."""
    with open(path, "rb") as handle:
        data = handle.read()
    pos = 8
    while pos + 8 <= len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        if kind == b"pHYs":
            x, _y, unit = struct.unpack(">IIB", data[pos + 8:pos + 17])
            return x * 0.0254 if unit == 1 else None
        pos += 12 + length
    return None


def _unfilter(raw, width, height, bpp):
    stride = width * bpp
    out = []
    previous = bytearray(stride)
    pos = 0
    for _ in range(height):
        kind = raw[pos]
        line = bytearray(raw[pos + 1:pos + 1 + stride])
        pos += 1 + stride
        if kind == 1:
            for i in range(bpp, stride):
                line[i] = (line[i] + line[i - bpp]) & 255
        elif kind == 2:
            line = bytearray((a + b) & 255 for a, b in zip(line, previous))
        elif kind == 3:
            for i in range(stride):
                left = line[i - bpp] if i >= bpp else 0
                line[i] = (line[i] + ((left + previous[i]) >> 1)) & 255
        elif kind == 4:
            for i in range(stride):
                left = line[i - bpp] if i >= bpp else 0
                up = previous[i]
                corner = previous[i - bpp] if i >= bpp else 0
                estimate = left + up - corner
                da, db, dc = abs(estimate - left), abs(estimate - up), abs(estimate - corner)
                guess = left if da <= db and da <= dc else (up if db <= dc else corner)
                line[i] = (line[i] + guess) & 255
        elif kind != 0:
            raise ValueError("unknown PNG filter %d" % kind)
        out.append(line)
        previous = line
    return out


def read(path):
    """Returns `(width, height, rgba_bytes)` of a PNG file."""
    with open(path, "rb") as handle:
        data = handle.read()
    if data[:8] != SIGNATURE:
        raise ValueError("%s is not a PNG" % path)
    pos = 8
    header = None
    palette = b""
    transparency = b""
    idat = bytearray()
    while pos + 8 <= len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"PLTE":
            palette = body
        elif kind == b"tRNS":
            transparency = body
        elif kind == b"IDAT":
            idat.extend(body)
        pos += 12 + length
    width, height, depth, colour, _compression, _filter, interlace = header
    if interlace:
        raise ValueError("an interlaced PNG is not read")
    if depth not in (8, 16):
        raise ValueError("only 8 and 16 bits per channel are read")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[colour]
    sample = depth // 8
    bpp = channels * sample
    lines = _unfilter(zlib.decompress(bytes(idat)), width, height, bpp)
    out = bytearray(width * height * 4)
    o = 0
    for line in lines:
        if sample == 2:
            line = line[0::2]
        if colour == 6:
            out[o:o + width * 4] = line
        elif colour == 2:
            for x in range(width):
                out[o + 4 * x:o + 4 * x + 3] = line[3 * x:3 * x + 3]
                out[o + 4 * x + 3] = 255
        elif colour == 0:
            for x in range(width):
                v = line[x]
                out[o + 4 * x:o + 4 * x + 4] = bytes((v, v, v, 255))
        elif colour == 4:
            for x in range(width):
                v = line[2 * x]
                out[o + 4 * x:o + 4 * x + 4] = bytes((v, v, v, line[2 * x + 1]))
        else:
            for x in range(width):
                index = line[x]
                alpha = transparency[index] if index < len(transparency) else 255
                out[o + 4 * x:o + 4 * x + 4] = palette[3 * index:3 * index + 3] + bytes((alpha,))
        o += width * 4
    return width, height, bytes(out)
