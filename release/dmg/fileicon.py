"""A custom icon for one file, the way Finder keeps it: an `icns` resource in the file's resource fork, and a flag in its Finder info.

Finder draws a file with its own icon when the file's `com.apple.FinderInfo` has the "custom icon" flag and its `com.apple.ResourceFork` holds
an `icns` resource with the id -16455. This is what "Get Info, paste an icon" leaves, written without Cocoa: the fork is built by hand
(one resource, so a few dozen bytes of tables around the picture) and both attributes are set with `setxattr`. The attributes live in the
file system of the volume, so they go into the disk image with the file and stay on a copy that a person makes.

    set_custom_icon("/Volumes/Cursio/Read me first.txt", open("readme_icon.icns", "rb").read())
    has_custom_icon("/Volumes/Cursio/Read me first.txt")           True
"""
import ctypes
import ctypes.util
import struct
import sys

ICON_RESOURCE_ID = -16455
FINDER_INFO = "com.apple.FinderInfo"
RESOURCE_FORK = "com.apple.ResourceFork"
# The Finder flag "this file has a custom icon" (kHasCustomIcon), the top byte of the two bytes at offset 8 of the 32 bytes of Finder info.
HAS_CUSTOM_ICON = 0x0400
# The Finder flag "show this file's name without its extension" (kExtensionIsHidden), in the same two bytes.
EXTENSION_IS_HIDDEN = 0x0010


def icns(entries):
    """An .icns file from (type, png bytes) pairs, e.g. ("ic07", ...) for 128 pixels and ("ic13", ...) for 128 points at 2x."""
    body = b"".join(kind.encode("ascii") + struct.pack(">I", 8 + len(data)) + data for kind, data in entries)
    return b"icns" + struct.pack(">I", 8 + len(body)) + body


def entries(data):
    """[(type, bytes)] of an .icns file: the reader of what `icns` writes."""
    if data[:4] != b"icns" or struct.unpack(">I", data[4:8])[0] != len(data):
        raise ValueError("this is not an icns file")
    out = []
    at = 8
    while at < len(data):
        kind, length = struct.unpack(">4sI", data[at:at + 8])
        out.append((kind.decode("ascii"), data[at + 8:at + length]))
        at += length
    return out


def resource_fork(data, kind=b"icns", resource_id=ICON_RESOURCE_ID):
    """The bytes of a resource fork that holds ONE resource: its 256 byte head, the data, and the map that says where it is."""
    block = struct.pack(">I", len(data)) + data
    data_at = 256
    map_at = data_at + len(block)
    types = struct.pack(">H", 0) + struct.pack(">4sHH", kind, 0, 2 + 8)
    reference = struct.pack(">hHB", resource_id, 0xFFFF, 0) + (0).to_bytes(3, "big") + struct.pack(">I", 0)
    type_list_at = 28
    names_at = type_list_at + len(types) + len(reference)
    the_map = bytes(16) + struct.pack(">IHH", 0, 0, 0) + struct.pack(">HH", type_list_at, names_at) + types + reference
    return struct.pack(">IIII", data_at, map_at, len(block), len(the_map)) + bytes(240) + block + the_map


def resources(fork):
    """{(type, id): data} of a resource fork: the reader of what `resource_fork` writes (and of any fork that is laid out the usual way)."""
    data_at, map_at, data_len, map_len = struct.unpack(">IIII", fork[:16])
    the_map = fork[map_at:map_at + map_len]
    if len(the_map) != map_len:
        raise ValueError("the map of the resource fork is cut")
    type_list_at, _names_at = struct.unpack(">HH", the_map[24:28])
    (count,) = struct.unpack(">H", the_map[type_list_at:type_list_at + 2])
    out = {}
    for n in range(count + 1):
        kind, members, refs_at = struct.unpack(">4sHH", the_map[type_list_at + 2 + 8 * n:type_list_at + 10 + 8 * n])
        for m in range(members + 1):
            at = type_list_at + refs_at + 12 * m
            resource_id, _name, _attrs = struct.unpack(">hHB", the_map[at:at + 5])
            offset = int.from_bytes(the_map[at + 5:at + 8], "big")
            (length,) = struct.unpack(">I", fork[data_at + offset:data_at + offset + 4])
            out[(kind, resource_id)] = fork[data_at + offset + 4:data_at + offset + 4 + length]
    return out


def finder_info(hide_extension=False):
    """The 32 bytes of Finder info of a file that has a custom icon and, when asked, shows its name without the extension."""
    return bytes(8) + struct.pack(">H", HAS_CUSTOM_ICON | (EXTENSION_IS_HIDDEN if hide_extension else 0)) + bytes(22)


# -- the attributes ----------------------------------------------------------------------------------------------------------------------

def available():
    """Whether attributes can be written here: macOS's `setxattr` (it has a `position` argument that Linux's has not)."""
    return sys.platform == "darwin" and ctypes.util.find_library("c") is not None


def _libc():
    libc = ctypes.CDLL(ctypes.util.find_library("c"), use_errno=True)
    libc.setxattr.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_uint32, ctypes.c_int]
    libc.setxattr.restype = ctypes.c_int
    libc.getxattr.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_uint32, ctypes.c_int]
    libc.getxattr.restype = ctypes.c_ssize_t
    return libc


def set_attribute(path, name, value):
    libc = _libc()
    if libc.setxattr(path.encode("utf-8"), name.encode("ascii"), value, len(value), 0, 0) != 0:
        error = ctypes.get_errno()
        raise OSError(error, "setxattr %s: %s" % (name, _strerror(error)), path)


def get_attribute(path, name):
    """The attribute's bytes, or None when the file has none of that name."""
    libc = _libc()
    size = libc.getxattr(path.encode("utf-8"), name.encode("ascii"), None, 0, 0, 0)
    if size < 0:
        return None
    buffer = ctypes.create_string_buffer(size)
    got = libc.getxattr(path.encode("utf-8"), name.encode("ascii"), buffer, size, 0, 0)
    return buffer.raw[:got] if got >= 0 else None


def _strerror(error):
    import os
    return os.strerror(error)


def set_custom_icon(path, icns_bytes, hide_extension=False):
    """Gives the file at `path` the icon in `icns_bytes`. The fork is written first: a file with the flag and no icon would show a blank."""
    set_attribute(path, RESOURCE_FORK, resource_fork(icns_bytes))
    set_attribute(path, FINDER_INFO, finder_info(hide_extension))


def has_custom_icon(path):
    """Whether the file has the flag and an icon resource to go with it."""
    info = get_attribute(path, FINDER_INFO)
    fork = get_attribute(path, RESOURCE_FORK)
    if not info or len(info) < 10 or not fork:
        return False
    if not struct.unpack(">H", info[8:10])[0] & HAS_CUSTOM_ICON:
        return False
    try:
        return (b"icns", ICON_RESOURCE_ID) in resources(fork)
    except (ValueError, struct.error):
        return False
