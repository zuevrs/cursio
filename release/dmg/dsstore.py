"""Reads and writes the `.DS_Store` file that Finder keeps in a folder: its window, its icons' places, its background.

The file is a small buddy-allocated store with one B-tree of records in it. This module reads any such file, and writes one that holds a
FEW records on a single page (a disk image's top folder has a handful: the window, and a place for each of three or four items), which is all
the disk image needs; a writer for a big folder would need a tree of pages and is not here.

File layout, all numbers big-endian, every block address counted from byte 4 of the file:

    0   00 00 00 01 'Bud1'                         the magic
    8   offset, size and offset again              of the root block (the allocator's own tables)
    20  16 bytes                                   addresses of the blocks that hold nodes (Finder does not read them)
    ... blocks. A block's address is `offset | log2(size)`, so a block of 4096 bytes at 0x1000 is 0x100c.
    root block: count of blocks, 0, a table of 256 block addresses (more in steps of 256), the table of contents (names, block numbers:
                only `DSDB`), and 32 lists of free buddy blocks, one for each power of two
    DSDB block: the number of the root node, its depth, the count of records, the count of nodes, the page size 4096
    a node:     0 for a leaf (else the number of the right-most child), the count of records, then the records
                (an inner node has a child's block number before each record)
    a record:   name (count of UTF-16 units, then the units), a 4 letter code, a 4 letter type, the value

Records are sorted by the name without regard to case and then by the code. Types: bool (1 byte), long and shor (4 bytes), blob (length,
bytes), ustr (count of units, units), type (4 letters), comp and dutc (8 bytes).

    records = read(open(".DS_Store", "rb").read())          [(name, code, type, value), ...] in the order of the file
    data = build([(".", "vSrn", "long", 1), ("a.txt", "Iloc", "blob", b"...")])
"""
import struct

PAGE = 0x1000
MAGIC = b"\x00\x00\x00\x01Bud1"
# The allocator hands out blocks inside [0, 2**31).
SPACE_BITS = 31


def sort_key(record):
    name, code = record[0], record[1]
    return (name.lower(), code)


# -- records ---------------------------------------------------------------------------------------------------------------------------

def encode_record(name, code, kind, value):
    units = name.encode("utf-16-be")
    out = struct.pack(">I", len(units) // 2) + units + code.encode("ascii") + kind.encode("ascii")
    if kind == "bool":
        out += struct.pack(">?", bool(value))
    elif kind in ("long", "shor"):
        out += struct.pack(">I", value)
    elif kind == "blob":
        out += struct.pack(">I", len(value)) + bytes(value)
    elif kind == "ustr":
        text = value.encode("utf-16-be")
        out += struct.pack(">I", len(text) // 2) + text
    elif kind == "type":
        out += value.encode("ascii")
    elif kind in ("comp", "dutc"):
        out += struct.pack(">Q", value)
    else:
        raise ValueError("record type %r is not known" % kind)
    return out


def decode_record(block, pos):
    """One record at `pos`; returns ((name, code, type, value), next position)."""
    (count,) = struct.unpack(">I", block[pos:pos + 4])
    pos += 4
    name = block[pos:pos + 2 * count].decode("utf-16-be")
    pos += 2 * count
    code = block[pos:pos + 4].decode("ascii")
    kind = block[pos + 4:pos + 8].decode("ascii")
    pos += 8
    if kind == "bool":
        value, pos = block[pos] != 0, pos + 1
    elif kind in ("long", "shor"):
        (value,) = struct.unpack(">I", block[pos:pos + 4])
        pos += 4
    elif kind == "blob":
        (length,) = struct.unpack(">I", block[pos:pos + 4])
        value, pos = bytes(block[pos + 4:pos + 4 + length]), pos + 4 + length
    elif kind == "ustr":
        (length,) = struct.unpack(">I", block[pos:pos + 4])
        value, pos = block[pos + 4:pos + 4 + 2 * length].decode("utf-16-be"), pos + 4 + 2 * length
    elif kind == "type":
        value, pos = block[pos:pos + 4].decode("ascii"), pos + 4
    elif kind in ("comp", "dutc"):
        (value,) = struct.unpack(">Q", block[pos:pos + 8])
        pos += 8
    else:
        raise ValueError("record type %r is not known" % kind)
    return (name, code, kind, value), pos


# -- the allocator -------------------------------------------------------------------------------------------------------------------

def free_lists(taken):
    """For each power of two, the offsets of the free buddy blocks, when the blocks in `taken` ((offset, size) pairs) are in use.

    Every gap between two taken blocks, and the space after the last one, is cut into the biggest aligned blocks that fit: the same
    answer an allocator that always took the lowest free block would leave.
    """
    lists = [[] for _ in range(32)]

    def gap(low, high):
        while low < high:
            width = 0
            while width < SPACE_BITS - 1 and low % (1 << (width + 1)) == 0 and low + (1 << (width + 1)) <= high:
                width += 1
            lists[width].append(low)
            low += 1 << width

    cursor = 0
    for offset, size in sorted(taken):
        gap(cursor, offset)
        cursor = offset + size
    gap(cursor, 1 << SPACE_BITS)
    return lists


def address(offset, size):
    return offset | (size.bit_length() - 1)


def _blocks(data):
    """The root block's tables: (the block addresses, the table of contents, the free lists)."""
    if data[:8] != MAGIC:
        raise ValueError("not a .DS_Store file")
    root_offset, root_size, again = struct.unpack(">III", data[8:20])
    if root_offset != again:
        raise ValueError("the two copies of the root block's address differ")
    root = data[root_offset + 4:root_offset + 4 + root_size]
    count, _ = struct.unpack(">II", root[:8])
    padded = (count + 255) & ~255
    table = list(struct.unpack(">%dI" % padded, root[8:8 + 4 * padded]))[:count]
    pos = 8 + 4 * padded
    (names,) = struct.unpack(">I", root[pos:pos + 4])
    pos += 4
    toc = {}
    for _ in range(names):
        length = root[pos]
        name = root[pos + 1:pos + 1 + length].decode("ascii")
        (number,) = struct.unpack(">I", root[pos + 1 + length:pos + 5 + length])
        toc[name] = number
        pos += 5 + length
    lists = []
    for _ in range(32):
        (n,) = struct.unpack(">I", root[pos:pos + 4])
        lists.append(list(struct.unpack(">%dI" % n, root[pos + 4:pos + 4 + 4 * n])))
        pos += 4 + 4 * n
    return table, toc, lists


def _block(data, addr):
    offset, size = addr & ~0x1F, 1 << (addr & 0x1F)
    return data[offset + 4:offset + 4 + size]


# -- reading -------------------------------------------------------------------------------------------------------------------------

def read(data):
    """Every record of the file, in the order of the tree. Raises ValueError for a file this module cannot follow."""
    table, toc, _ = _blocks(data)
    root, _levels, count, _nodes, page = struct.unpack(">5I", _block(data, table[toc["DSDB"]])[:20])
    out = []

    def walk(number, depth):
        if depth > 16:
            raise ValueError("the tree is too deep")
        block = _block(data, table[number])
        right, n = struct.unpack(">II", block[:8])
        pos = 8
        for _ in range(n):
            if right:
                (child,) = struct.unpack(">I", block[pos:pos + 4])
                walk(child, depth + 1)
                pos += 4
            record, pos = decode_record(block, pos)
            out.append(record)
        if right:
            walk(right, depth + 1)

    walk(root, 0)
    if len(out) != count:
        raise ValueError("the file says %d records and holds %d" % (count, len(out)))
    return out


def table(records):
    """The records as {name: {code: value}}, for a reader that wants to look a thing up."""
    out = {}
    for name, code, _kind, value in records:
        out.setdefault(name, {})[code] = value
    return out


# -- writing -------------------------------------------------------------------------------------------------------------------------

def build(records):
    """The bytes of a .DS_Store that holds `records` (a list of (name, code, type, value)) on one page."""
    records = sorted(records, key=sort_key)
    node = struct.pack(">II", 0, len(records)) + b"".join(encode_record(*r) for r in records)
    if len(node) > PAGE:
        raise ValueError("%d bytes of records do not fit on one page of %d" % (len(node), PAGE))
    # Where each block goes: the head takes the first 32 bytes, then the DSDB block, the one page of records, and last the root block, as in
    # the files Finder writes.
    info_at, node_at, root_at = 0x20, 0x1000, 0x2000
    addresses = [address(root_at, 0x800), address(info_at, 32), address(node_at, PAGE)]
    lists = free_lists([(0, 32), (info_at, 32), (root_at, 0x800), (node_at, PAGE)])

    root = struct.pack(">II", len(addresses), 0) + struct.pack(">256I", *(addresses + [0] * (256 - len(addresses))))
    root += struct.pack(">I", 1) + bytes([4]) + b"DSDB" + struct.pack(">I", 1)
    for blocks in lists:
        root += struct.pack(">I", len(blocks)) + struct.pack(">%dI" % len(blocks), *blocks)
    root = root.ljust(0x800, b"\0")

    out = bytearray(root_at + 0x800 + 4)
    out[0:36] = MAGIC + struct.pack(">III", root_at, 0x800, root_at) + struct.pack(">4I", addresses[2], 0, 0, 0)
    out[info_at + 4:info_at + 4 + 32] = struct.pack(">5I", 2, 0, len(records), 1, PAGE).ljust(32, b"\0")
    out[root_at + 4:root_at + 4 + 0x800] = root
    out[node_at + 4:node_at + 4 + PAGE] = node.ljust(PAGE, b"\0")
    return bytes(out)
