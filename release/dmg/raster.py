"""A small 2D painter for the pictures of the disk image, in plain Python.

It is not a general library. It draws what the installer window needs: a float canvas, discs, segments, rounded rectangles and
soft shadows from signed distances (the edge of each shape is anti-aliased by its distance to the edge in pixels), an image laid
on the canvas with a turn and a scale, and text out of a TrueType font (the system font, as Finder's own labels are), filled by
scanlines with sub-scanline coverage. Colours are floats 0..1 in sRGB and a pixel is blended as `dst * (1 - a) + src * a`.

Nothing here is fast, and nothing needs to be: a picture is drawn once by a developer and the PNG is kept in the repository.
"""
import math
import struct
from array import array

import pngio

# A 4 x 4 ordered dither. The picture is dark and smooth, and 8 bits per channel would show bands in it; the pattern breaks them up and, being
# periodic, it costs the PNG almost nothing (random noise would make the file three times larger).
BAYER = ((0, 8, 2, 10), (12, 4, 14, 6), (3, 11, 1, 9), (15, 7, 13, 5))


def clamp01(v):
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def mix(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)


def hex_colour(text):
    text = text.lstrip("#")
    return tuple(int(text[i:i + 2], 16) / 255.0 for i in (0, 2, 4))


def luminance(rgb):
    """Relative luminance (WCAG) of an sRGB colour given as floats 0..1."""
    def lin(c):
        return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4
    return 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])


def contrast(a, b):
    la, lb = luminance(a), luminance(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


class Canvas:
    """`width` x `height` pixels of RGB floats; `alpha` canvases (for icons) carry a coverage channel as well."""

    def __init__(self, width, height, fill=(0.0, 0.0, 0.0), alpha=False):
        self.w, self.h = width, height
        self.alpha = alpha
        self.px = array("f", list(fill) * (width * height))
        self.a = array("f", [0.0] * (width * height)) if alpha else None

    # -- blending ------------------------------------------------------------------------------------------------------------------

    def blend(self, x, y, colour, amount):
        """Lays `colour` over the pixel (x, y) with coverage `amount` (0..1); a point outside the canvas is ignored."""
        if amount <= 0.0 or x < 0 or y < 0 or x >= self.w or y >= self.h:
            return
        i = y * self.w + x
        p = self.px
        j = 3 * i
        if self.a is None:
            p[j] += (colour[0] - p[j]) * amount
            p[j + 1] += (colour[1] - p[j + 1]) * amount
            p[j + 2] += (colour[2] - p[j + 2]) * amount
            return
        # Over operator with an alpha channel (the colours are stored straight, not premultiplied).
        da = self.a[i]
        out = amount + da * (1.0 - amount)
        if out <= 0.0:
            return
        for k in range(3):
            p[j + k] = (colour[k] * amount + p[j + k] * da * (1.0 - amount)) / out
        self.a[i] = out

    # -- shapes --------------------------------------------------------------------------------------------------------------------

    def shape(self, box, distance, fill, opacity=1.0, feather=0.5):
        """Paints every pixel of `box` (x0, y0, x1, y1) whose signed `distance(px, py)` to a shape's edge is negative inside, positive outside.
        `fill` is a colour or a function of the pixel centre returning one."""
        x0, y0, x1, y1 = box
        x0, y0 = max(0, int(math.floor(x0))), max(0, int(math.floor(y0)))
        x1, y1 = min(self.w, int(math.ceil(x1))), min(self.h, int(math.ceil(y1)))
        callable_fill = callable(fill)
        for y in range(y0, y1):
            for x in range(x0, x1):
                d = distance(x + 0.5, y + 0.5)
                cov = feather - d
                if cov <= 0.0:
                    continue
                cov = 1.0 if cov > 1.0 else cov
                self.blend(x, y, fill(x + 0.5, y + 0.5) if callable_fill else fill, cov * opacity)

    def disc(self, cx, cy, r, colour, opacity=1.0):
        self.shape((cx - r - 1, cy - r - 1, cx + r + 1, cy + r + 1), lambda x, y: math.hypot(x - cx, y - cy) - r, colour, opacity)

    def ring(self, cx, cy, r, width, colour, opacity=1.0):
        half = width / 2.0
        self.shape((cx - r - width, cy - r - width, cx + r + width, cy + r + width),
                   lambda x, y: abs(math.hypot(x - cx, y - cy) - r) - half, colour, opacity)

    def segment(self, x0, y0, x1, y1, width, colour, opacity=1.0):
        """A line with round ends."""
        half = width / 2.0
        dx, dy = x1 - x0, y1 - y0
        length2 = dx * dx + dy * dy or 1e-9

        def distance(x, y):
            t = clamp01(((x - x0) * dx + (y - y0) * dy) / length2)
            return math.hypot(x - (x0 + t * dx), y - (y0 + t * dy)) - half

        self.shape((min(x0, x1) - half - 1, min(y0, y1) - half - 1, max(x0, x1) + half + 1, max(y0, y1) + half + 1), distance, colour, opacity)

    def round_rect(self, x, y, w, h, radius, fill, opacity=1.0, inset=0.0):
        """A rounded rectangle; `inset` shrinks it on all sides (for a rim drawn inside the edge)."""
        cx, cy = x + w / 2.0, y + h / 2.0
        hw, hh = w / 2.0 - inset, h / 2.0 - inset
        r = max(0.0, radius - inset)

        def distance(px, py):
            qx, qy = abs(px - cx) - (hw - r), abs(py - cy) - (hh - r)
            return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r

        self.shape((x, y, x + w, y + h), distance, fill, opacity)

    def rim(self, x, y, w, h, radius, width, colour, opacity=1.0):
        """The outline of a rounded rectangle, `width` thick and inside its edge."""
        cx, cy = x + w / 2.0, y + h / 2.0
        hw, hh = w / 2.0, h / 2.0
        r = radius

        def distance(px, py):
            qx, qy = abs(px - cx) - (hw - r), abs(py - cy) - (hh - r)
            outer = math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r
            return max(outer, -outer - width)

        self.shape((x, y, x + w, y + h), distance, colour, opacity)

    def shadow(self, x, y, w, h, radius, blur, colour, opacity):
        """The soft shadow of a rounded rectangle: the Gaussian-blurred edge, from the error function of the distance."""
        cx, cy = x + w / 2.0, y + h / 2.0
        hw, hh = w / 2.0, h / 2.0
        sigma = max(blur / 2.0, 0.5)
        reach = blur * 1.6
        k = 1.0 / (sigma * math.sqrt(2.0))

        def distance(px, py):
            qx, qy = abs(px - cx) - (hw - radius), abs(py - cy) - (hh - radius)
            return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - radius

        x0, y0 = max(0, int(x - reach)), max(0, int(y - reach))
        x1, y1 = min(self.w, int(x + w + reach) + 1), min(self.h, int(y + h + reach) + 1)
        for py in range(y0, y1):
            for px in range(x0, x1):
                d = distance(px + 0.5, py + 0.5)
                if d > reach:
                    continue
                cov = 0.5 * (1.0 - math.erf(d * k))
                self.blend(px, py, colour, cov * opacity)

    def radial(self, cx, cy, radius, colour, opacity, power=2.0):
        """A soft glow: opacity falls from `opacity` at the centre to nothing at `radius` as `(1 - t) ** power`."""
        x0, y0, x1, y1 = max(0, int(cx - radius)), max(0, int(cy - radius)), min(self.w, int(cx + radius) + 1), min(self.h, int(cy + radius) + 1)
        for y in range(y0, y1):
            for x in range(x0, x1):
                t = math.hypot(x + 0.5 - cx, y + 0.5 - cy) / radius
                if t < 1.0:
                    self.blend(x, y, colour, opacity * (1.0 - t) ** power)

    # -- images --------------------------------------------------------------------------------------------------------------------

    def image(self, rgba, iw, ih, cx, cy, scale, turn=0.0, opacity=1.0, tint=None, box=None):
        """Lays an RGBA image (bytes, from `pngio.read`) with its centre at (cx, cy), drawn `scale` times as large and turned by `turn`
        radians, bilinearly sampled. `tint` replaces its colours (its alpha stays); `box` limits the area that is painted."""
        cos, sin = math.cos(turn), math.sin(turn)
        half_w, half_h = iw * scale / 2.0, ih * scale / 2.0
        reach = math.hypot(half_w, half_h)
        x0, y0, x1, y1 = max(0, int(cx - reach)), max(0, int(cy - reach)), min(self.w, int(cx + reach) + 1), min(self.h, int(cy + reach) + 1)
        if box:
            x0, y0, x1, y1 = max(x0, box[0]), max(y0, box[1]), min(x1, box[2]), min(y1, box[3])
        inv = 1.0 / scale
        # Shrinking an image to under half its size with bilinear sampling alone aliases: the caller averages it down first (`downscale`).
        for y in range(y0, y1):
            for x in range(x0, x1):
                dx, dy = x + 0.5 - cx, y + 0.5 - cy
                u = (dx * cos + dy * sin) * inv + iw / 2.0
                v = (-dx * sin + dy * cos) * inv + ih / 2.0
                if u < 0.0 or v < 0.0 or u >= iw or v >= ih:
                    continue
                r, g, b, a = _sample(rgba, iw, ih, u - 0.5, v - 0.5)
                if a <= 0.0:
                    continue
                self.blend(x, y, tint if tint else (r, g, b), a * opacity)

    # -- text ----------------------------------------------------------------------------------------------------------------------

    def text(self, font, string, x, baseline, size, colour, opacity=1.0, tracking=0.0):
        """Draws `string` with its left end at `x` and its baseline at `baseline` (pixels); `size` is the em in pixels."""
        pen = x
        for ch in string:
            gid = font.glyph_id(ch)
            contours = font.outline(gid)
            if contours:
                scale = size / font.units_per_em
                placed = [[(pen + px * scale, baseline - py * scale) for (px, py) in contour] for contour in contours]
                self._fill(placed, colour, opacity)
            pen += font.advance(gid) * size / font.units_per_em + tracking
        return pen - x

    def polygon(self, points, colour, opacity=1.0):
        """A filled polygon of (x, y) points, anti-aliased by the same scanlines as the glyphs."""
        self._fill([points], colour, opacity)

    def _fill(self, polygons, colour, opacity, subscanlines=16):
        xs = [p[0] for poly in polygons for p in poly]
        ys = [p[1] for poly in polygons for p in poly]
        left, right = max(0, int(math.floor(min(xs)))), min(self.w, int(math.ceil(max(xs))) + 1)
        top, bottom = max(0, int(math.floor(min(ys)))), min(self.h, int(math.ceil(max(ys))) + 1)
        edges = []
        for poly in polygons:
            n = len(poly)
            for i in range(n):
                xa, ya = poly[i]
                xb, yb = poly[(i + 1) % n]
                if ya == yb:
                    continue
                if ya < yb:
                    edges.append((ya, yb, xa, (xb - xa) / (yb - ya), 1))
                else:
                    edges.append((yb, ya, xb, (xa - xb) / (ya - yb), -1))
        for row in range(top, bottom):
            cover = [0.0] * (right - left + 2)
            for s in range(subscanlines):
                y = row + (s + 0.5) / subscanlines
                hits = sorted((xa + (y - ya) * slope, d) for (ya, yb, xa, slope, d) in edges if ya <= y < yb)
                winding = 0
                for k in range(len(hits) - 1):
                    winding += hits[k][1]
                    if winding:
                        a, b = hits[k][0] - left, hits[k + 1][0] - left
                        if b <= 0 or a >= right - left:
                            continue
                        a, b = max(a, 0.0), min(b, float(right - left))
                        ia, ib = int(a), int(b)
                        if ia == ib:
                            cover[ia] += (b - a) / subscanlines
                        else:
                            cover[ia] += (ia + 1 - a) / subscanlines
                            for i in range(ia + 1, ib):
                                cover[i] += 1.0 / subscanlines
                            cover[ib] += (b - ib) / subscanlines
            for i in range(right - left):
                if cover[i] > 0.0:
                    self.blend(left + i, row, colour, min(cover[i], 1.0) * opacity)

    # -- output --------------------------------------------------------------------------------------------------------------------

    def rows(self):
        """The canvas as 8-bit rows: RGB for a plain canvas, RGBA for one with alpha; dithered by the 4 x 4 pattern."""
        out = []
        w = self.w
        p = self.px
        for y in range(self.h):
            line = bytearray(w * (4 if self.a is not None else 3))
            pattern = BAYER[y & 3]
            for x in range(w):
                t = (pattern[x & 3] + 0.5) / 16.0
                j = 3 * (y * w + x)
                if self.a is None:
                    o = 3 * x
                    for k in range(3):
                        v = int(p[j + k] * 255.0 + t)
                        line[o + k] = 0 if v < 0 else (255 if v > 255 else v)
                else:
                    o = 4 * x
                    for k in range(3):
                        v = int(p[j + k] * 255.0 + t)
                        line[o + k] = 0 if v < 0 else (255 if v > 255 else v)
                    line[o + 3] = max(0, min(255, int(self.a[y * w + x] * 255.0 + 0.5)))
            out.append(bytes(line))
        return out

    def save(self, path, dpi=72):
        pngio.write(path, self.w, self.h, self.rows(), 4 if self.a is not None else 3, dpi)

    def png(self, dpi=72):
        """The canvas as the bytes of a PNG."""
        return pngio.encode(self.w, self.h, self.rows(), 4 if self.a is not None else 3, dpi)


def _sample(rgba, iw, ih, u, v):
    """Bilinear sample of an RGBA image at (u, v) in pixels; colours are weighted by alpha so that an edge does not pick up the colour of nothing."""
    x0, y0 = int(math.floor(u)), int(math.floor(v))
    fx, fy = u - x0, v - y0
    acc_r = acc_g = acc_b = acc_a = 0.0
    for (ox, oy, wgt) in ((0, 0, (1 - fx) * (1 - fy)), (1, 0, fx * (1 - fy)), (0, 1, (1 - fx) * fy), (1, 1, fx * fy)):
        x, y = min(max(x0 + ox, 0), iw - 1), min(max(y0 + oy, 0), ih - 1)
        i = 4 * (y * iw + x)
        a = rgba[i + 3] / 255.0 * wgt
        acc_r += rgba[i] / 255.0 * a
        acc_g += rgba[i + 1] / 255.0 * a
        acc_b += rgba[i + 2] / 255.0 * a
        acc_a += a
    if acc_a <= 0.0:
        return 0.0, 0.0, 0.0, 0.0
    return acc_r / acc_a, acc_g / acc_a, acc_b / acc_a, acc_a


def downscale(rgba, w, h, factor):
    """Averages whole boxes of `factor` x `factor` pixels (alpha-weighted); the result is (w // factor, h // factor, rgba)."""
    nw, nh = w // factor, h // factor
    out = bytearray(nw * nh * 4)
    area = factor * factor
    for y in range(nh):
        for x in range(nw):
            sr = sg = sb = sa = 0
            for yy in range(y * factor, y * factor + factor):
                base = 4 * (yy * w + x * factor)
                for xx in range(factor):
                    a = rgba[base + 4 * xx + 3]
                    sr += rgba[base + 4 * xx] * a
                    sg += rgba[base + 4 * xx + 1] * a
                    sb += rgba[base + 4 * xx + 2] * a
                    sa += a
            o = 4 * (y * nw + x)
            if sa:
                out[o], out[o + 1], out[o + 2] = int(sr / sa), int(sg / sa), int(sb / sa)
            out[o + 3] = sa // area
    return nw, nh, bytes(out)


class Font:
    """The outlines of a TrueType font (`glyf`): cmap, metrics and glyphs, simple and composite. Its default instance is read: a variable
    font's variations are not applied, which for the system font is its regular weight."""

    def __init__(self, path, index=0):
        with open(path, "rb") as handle:
            self.data = handle.read()
        d = self.data
        base = 0
        if d[:4] == b"ttcf":
            base = struct.unpack(">I", d[12 + 4 * index:16 + 4 * index])[0]
        count = struct.unpack(">H", d[base + 4:base + 6])[0]
        self.tables = {}
        for i in range(count):
            tag, _sum, off, length = struct.unpack(">4sIII", d[base + 12 + 16 * i:base + 28 + 16 * i])
            self.tables[tag.decode("latin-1")] = (off, length)
        head = self.tables["head"][0]
        self.units_per_em = struct.unpack(">H", d[head + 18:head + 20])[0]
        self.loca_long = struct.unpack(">h", d[head + 50:head + 52])[0] == 1
        self.num_glyphs = struct.unpack(">H", d[self.tables["maxp"][0] + 4:self.tables["maxp"][0] + 6])[0]
        hhea = self.tables["hhea"][0]
        self.ascent, self.descent = struct.unpack(">hh", d[hhea + 4:hhea + 8])
        self.num_hmetrics = struct.unpack(">H", d[hhea + 34:hhea + 36])[0]
        self._cmap = self._read_cmap()
        self._cache = {}

    def _read_cmap(self):
        off = self.tables["cmap"][0]
        d = self.data
        n = struct.unpack(">H", d[off + 2:off + 4])[0]
        best = None
        for i in range(n):
            platform, encoding, sub = struct.unpack(">HHI", d[off + 4 + 8 * i:off + 12 + 8 * i])
            rank = 3 if (platform, encoding) == (3, 10) else 2 if (platform, encoding) == (3, 1) else 1 if platform == 0 else 0
            if rank and (best is None or rank > best[0]):
                best = (rank, off + sub)
        if best is None:
            raise ValueError("the font has no Unicode cmap")
        at = best[1]
        fmt = struct.unpack(">H", d[at:at + 2])[0]
        mapping = {}
        if fmt == 4:
            segs = struct.unpack(">H", d[at + 6:at + 8])[0] // 2
            ends = struct.unpack(">%dH" % segs, d[at + 14:at + 14 + 2 * segs])
            starts = struct.unpack(">%dH" % segs, d[at + 16 + 2 * segs:at + 16 + 4 * segs])
            deltas = struct.unpack(">%dh" % segs, d[at + 16 + 4 * segs:at + 16 + 6 * segs])
            range_at = at + 16 + 6 * segs
            offsets = struct.unpack(">%dH" % segs, d[range_at:range_at + 2 * segs])
            for s in range(segs):
                for code in range(starts[s], min(ends[s], 0xFFFE) + 1):
                    if offsets[s] == 0:
                        gid = (code + deltas[s]) & 0xFFFF
                    else:
                        pos = range_at + 2 * s + offsets[s] + 2 * (code - starts[s])
                        gid = struct.unpack(">H", d[pos:pos + 2])[0]
                        if gid:
                            gid = (gid + deltas[s]) & 0xFFFF
                    if gid:
                        mapping[code] = gid
        elif fmt == 12:
            groups = struct.unpack(">I", d[at + 12:at + 16])[0]
            for g in range(groups):
                first, last, gid = struct.unpack(">III", d[at + 16 + 12 * g:at + 28 + 12 * g])
                for code in range(first, last + 1):
                    mapping[code] = gid + code - first
        else:
            raise ValueError("cmap format %d is not read" % fmt)
        return mapping

    def glyph_id(self, ch):
        return self._cmap.get(ord(ch), 0)

    def advance(self, gid):
        off = self.tables["hmtx"][0]
        i = min(gid, self.num_hmetrics - 1)
        return struct.unpack(">H", self.data[off + 4 * i:off + 4 * i + 2])[0]

    def _glyph_range(self, gid):
        loca = self.tables["loca"][0]
        if self.loca_long:
            a, b = struct.unpack(">II", self.data[loca + 4 * gid:loca + 4 * gid + 8])
        else:
            a, b = struct.unpack(">HH", self.data[loca + 2 * gid:loca + 2 * gid + 4])
            a, b = a * 2, b * 2
        return self.tables["glyf"][0] + a, b - a

    def outline(self, gid, depth=0):
        """The contours of a glyph as lists of (x, y) in font units, curves flattened into short lines."""
        if gid in self._cache:
            return self._cache[gid]
        start, length = self._glyph_range(gid)
        result = []
        if length > 0 and depth < 6:
            d = self.data
            contours = struct.unpack(">h", d[start:start + 2])[0]
            if contours >= 0:
                result = self._simple(start, contours)
            else:
                result = self._composite(start, depth)
        self._cache[gid] = result
        return result

    def _simple(self, start, contours):
        d = self.data
        ends = struct.unpack(">%dH" % contours, d[start + 10:start + 10 + 2 * contours])
        pos = start + 10 + 2 * contours
        pos += 2 + struct.unpack(">H", d[pos:pos + 2])[0]
        total = ends[-1] + 1
        flags = []
        while len(flags) < total:
            f = d[pos]
            pos += 1
            flags.append(f)
            if f & 8:
                flags.extend([f] * d[pos])
                pos += 1
        xs, ys, value = [], [], 0
        for f in flags:
            if f & 2:
                delta = d[pos]
                pos += 1
                value += delta if f & 16 else -delta
            elif not f & 16:
                value += struct.unpack(">h", d[pos:pos + 2])[0]
                pos += 2
            xs.append(value)
        value = 0
        for f in flags:
            if f & 4:
                delta = d[pos]
                pos += 1
                value += delta if f & 32 else -delta
            elif not f & 32:
                value += struct.unpack(">h", d[pos:pos + 2])[0]
                pos += 2
            ys.append(value)
        out, first = [], 0
        for end in ends:
            pts = [(xs[i], ys[i], flags[i] & 1) for i in range(first, end + 1)]
            out.append(_flatten(pts))
            first = end + 1
        return out

    def _composite(self, start, depth):
        d = self.data
        pos = start + 10
        out = []
        while True:
            flags, gid = struct.unpack(">HH", d[pos:pos + 4])
            pos += 4
            if flags & 1:
                a1, a2 = struct.unpack(">hh", d[pos:pos + 4]) if flags & 2 else struct.unpack(">HH", d[pos:pos + 4])
                pos += 4
            else:
                a1, a2 = struct.unpack(">bb", d[pos:pos + 2]) if flags & 2 else struct.unpack(">BB", d[pos:pos + 2])
                pos += 2
            dx, dy = (a1, a2) if flags & 2 else (0, 0)
            a, b, c, e = 1.0, 0.0, 0.0, 1.0
            if flags & 8:
                a = e = struct.unpack(">h", d[pos:pos + 2])[0] / 16384.0
                pos += 2
            elif flags & 0x40:
                a, e = (v / 16384.0 for v in struct.unpack(">hh", d[pos:pos + 4]))
                pos += 4
            elif flags & 0x80:
                a, b, c, e = (v / 16384.0 for v in struct.unpack(">hhhh", d[pos:pos + 8]))
                pos += 8
            for contour in self.outline(gid, depth + 1):
                out.append([(a * x + c * y + dx, b * x + e * y + dy) for (x, y) in contour])
            if not flags & 0x20:
                break
        return out

    def measure(self, string, size, tracking=0.0):
        return sum(self.advance(self.glyph_id(ch)) * size / self.units_per_em + tracking for ch in string)


def _flatten(points, steps=7):
    """TrueType points (x, y, on_curve) of one contour as a polygon: quadratic curves are cut into `steps` lines."""
    n = len(points)
    if n == 0:
        return []
    # Start at an on-curve point; with none, at the middle of the first two off-curve points.
    for k in range(n):
        if points[k][2]:
            points = points[k:] + points[:k]
            break
    else:
        mid = ((points[0][0] + points[1][0]) / 2.0, (points[0][1] + points[1][1]) / 2.0, 1)
        points = [mid] + points[1:] + points[:1]
    out = [(points[0][0], points[0][1])]
    cur = points[0]
    i = 1
    total = len(points)
    while i <= total:
        p = points[i % total]
        if p[2]:
            out.append((p[0], p[1]))
            cur = p
            i += 1
            continue
        nxt = points[(i + 1) % total]
        if nxt[2]:
            end = nxt
            i += 2
        else:
            end = ((p[0] + nxt[0]) / 2.0, (p[1] + nxt[1]) / 2.0, 1)
            i += 1
        for s in range(1, steps + 1):
            t = s / float(steps)
            u = 1.0 - t
            out.append((u * u * cur[0] + 2 * u * t * p[0] + t * t * end[0], u * u * cur[1] + 2 * u * t * p[1] + t * t * end[1]))
        cur = end
    if len(out) > 1 and out[0] == out[-1]:
        out.pop()
    return out
