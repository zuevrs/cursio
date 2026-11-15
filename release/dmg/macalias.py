"""A Mac alias record for a file, the kind Finder keeps in a folder's .DS_Store for the folder's background picture.

A folder window remembers its background as an alias (the version 2 record of the Alias Manager) in the `icvp` entry of the folder. Finder
finds the picture again by the volume's name and creation date, the number of the file on the volume and the names on the way down to it, so
the record is built from the real values of a file on a mounted volume, after everything is on the volume, never guessed beforehand.

The layout is Apple's: an 8 byte head (creator, length, version), a fixed part of 142 bytes (kind, volume, folder number, file, dates, ...)
and then tagged items, each padded to an even length, ended by a tag of -1.

    alias = for_file(path, volume_root, "Cursio", "/Volumes/Cursio")      the bytes that go into the entry
    fields = parse(alias)                                                  the same, read back (checks and tests use it)
"""
import os
import struct
import unicodedata

# Seconds from 1904-01-01 (where the old Mac clocks begin) to 1970-01-01.
HFS_EPOCH = 2082844800

TAG_CARBON_FOLDER_NAME = 0
TAG_CNID_PATH = 1
TAG_CARBON_PATH = 2
TAG_UNICODE_FILENAME = 14
TAG_UNICODE_VOLUME_NAME = 15
TAG_HIGH_RES_VOLUME_CREATION_DATE = 16
TAG_HIGH_RES_CREATION_DATE = 17
TAG_POSIX_PATH = 18
TAG_POSIX_PATH_TO_MOUNTPOINT = 19

FIXED = ">h28pI2shI64pII4s4shhI2s10s"
HEAD = ">4shh"


def hfs_date(unix_seconds):
    return int(unix_seconds) + HFS_EPOCH


def _birth(stat_result):
    # The date a file was made: macOS keeps it as st_birthtime. Anything else keeps only the change time, which is near enough there.
    return getattr(stat_result, "st_birthtime", stat_result.st_ctime)


def _mac_roman(text):
    return text.encode("mac_roman", "replace")


def _tag(code, data):
    out = struct.pack(">hh", code, len(data)) + data
    return out + b"\0" if len(data) & 1 else out


def _unicode(text):
    units = text.encode("utf-16-be")
    return struct.pack(">h", len(units) // 2) + units


def for_file(path, volume_root, volume_name, mount_point):
    """The alias record of `path`, a file on the volume whose root folder is `volume_root`.

    `volume_name` is what the volume is called; `mount_point` is where people will see it mounted (the volume is mounted somewhere private
    while the image is made, and the alias must name the place a person's Mac will use).
    """
    path, volume_root = os.path.abspath(path), os.path.abspath(volume_root)
    parts = os.path.relpath(path, volume_root).split(os.sep)
    if parts[0] == os.pardir:
        raise ValueError("the file is not on the volume")
    root = os.stat(volume_root)
    target = os.stat(path)
    parent = os.stat(os.path.dirname(path))
    # The numbers of every folder and the file on the way down from the root: the record's own way of finding a file again.
    numbers, here = [], volume_root
    for part in parts:
        here = os.path.join(here, part)
        numbers.append(os.stat(here).st_ino)
    # Finder writes names in the form HFS+ keeps them (decomposed).
    file_name = unicodedata.normalize("NFD", parts[-1])
    folder_name = unicodedata.normalize("NFD", parts[-2]) if len(parts) > 1 else volume_name

    fixed = struct.pack(
        FIXED,
        0,                                  # kind: a file (1 is a folder)
        _mac_roman(volume_name),
        hfs_date(_birth(root)),             # the volume's creation date: its root folder's
        b"H+",                              # signature of the volume's format
        0,                                  # a fixed disk
        parent.st_ino,
        _mac_roman(file_name),
        target.st_ino,
        hfs_date(_birth(target)),
        b"\0\0\0\0", b"\0\0\0\0",           # file type and creator: none, as for any file made today
        -1, -1,                             # levels up and down: not limited
        0,                                  # volume attributes
        b"\0\0",                            # file system id
        bytes(10),
    )
    body = [
        _tag(TAG_CARBON_FOLDER_NAME, _mac_roman(folder_name)),
        _tag(TAG_HIGH_RES_VOLUME_CREATION_DATE, struct.pack(">Q", hfs_date(_birth(root)) << 16)),
        _tag(TAG_HIGH_RES_CREATION_DATE, struct.pack(">Q", hfs_date(_birth(target)) << 16)),
        _tag(TAG_CNID_PATH, struct.pack(">%dI" % len(numbers), *numbers)),
        _tag(TAG_CARBON_PATH, _mac_roman(":".join([volume_name] + [unicodedata.normalize("NFD", p) for p in parts]))),
        _tag(TAG_UNICODE_FILENAME, _unicode(file_name)),
        _tag(TAG_UNICODE_VOLUME_NAME, _unicode(volume_name)),
        _tag(TAG_POSIX_PATH, ("/" + "/".join(parts)).encode("utf-8")),
        _tag(TAG_POSIX_PATH_TO_MOUNTPOINT, mount_point.encode("utf-8")),
        struct.pack(">hh", -1, 0),
    ]
    size = struct.calcsize(HEAD) + len(fixed) + sum(len(b) for b in body)
    return struct.pack(HEAD, b"\0\0\0\0", size, 2) + fixed + b"".join(body)


def parse(data):
    """What an alias record says, as a dict; raises ValueError when it is not a version 2 record that ends where it says."""
    head = struct.calcsize(HEAD)
    if len(data) < head + struct.calcsize(FIXED):
        raise ValueError("an alias record is at least 150 bytes")
    _creator, size, version = struct.unpack(HEAD, data[:head])
    if version != 2:
        raise ValueError("alias version %d is not understood" % version)
    if size != len(data):
        raise ValueError("the alias says %d bytes and has %d" % (size, len(data)))
    (kind, volume, volume_date, signature, volume_type, folder_id, name, number, date, _type, _creator, _from, _to, _attrs, _fsid, _rest) = \
        struct.unpack(FIXED, data[head:head + struct.calcsize(FIXED)])
    out = {
        "kind": kind,
        "volume_name": volume.decode("mac_roman"),
        "volume_date": volume_date,
        "folder_cnid": folder_id,
        "file_name": name.decode("mac_roman"),
        "cnid": number,
        "date": date,
        "tags": {},
    }
    pos = head + struct.calcsize(FIXED)
    while pos + 4 <= len(data):
        code, length = struct.unpack(">hh", data[pos:pos + 4])
        pos += 4
        if code == -1:
            break
        item = data[pos:pos + length]
        pos += length + (length & 1)
        out["tags"][code] = item
    else:
        raise ValueError("the alias has no end tag")
    tags = out["tags"]
    if TAG_CNID_PATH in tags:
        out["cnid_path"] = list(struct.unpack(">%dI" % (len(tags[TAG_CNID_PATH]) // 4), tags[TAG_CNID_PATH]))
    if TAG_UNICODE_FILENAME in tags:
        units = struct.unpack(">h", tags[TAG_UNICODE_FILENAME][:2])[0]
        out["unicode_name"] = tags[TAG_UNICODE_FILENAME][2:2 + 2 * units].decode("utf-16-be")
    if TAG_POSIX_PATH in tags:
        out["posix_path"] = tags[TAG_POSIX_PATH].decode("utf-8")
    if TAG_POSIX_PATH_TO_MOUNTPOINT in tags:
        out["mount_point"] = tags[TAG_POSIX_PATH_TO_MOUNTPOINT].decode("utf-8")
    if TAG_CARBON_PATH in tags:
        out["carbon_path"] = tags[TAG_CARBON_PATH].decode("mac_roman")
    return out
