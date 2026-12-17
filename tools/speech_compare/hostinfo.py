"""The computer in a few facts, read the way each system answers fastest, and on Windows never through WMI.

Python 3.12 and newer answer `platform.platform()`, `platform.machine()` and `platform.uname()` on Windows with a query to
Windows Management (WMI). On a computer where that service is slow or stuck the query never returns, and with it
nothing that wants to say which computer a result came from. This module reads the same facts from the registry, the
process environment and one kernel call, which answer at once, and only on Windows. Nothing here writes anything.
"""

import ctypes
import os
import sys


def _registry_value(path, name, view=0):
    """One value under HKEY_LOCAL_MACHINE, or None when it is not there or cannot be read."""
    try:
        import winreg  # pylint: disable=import-outside-toplevel

        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, path, 0, winreg.KEY_READ | view) as key:
            return winreg.QueryValueEx(key, name)[0]
    except (ImportError, OSError):
        return None


def windows_name():
    """`Windows 11 25H2 build 26200.8457`: the product, the release, the build and its update revision."""
    version = sys.getwindowsversion()
    # The product name that the registry keeps still says Windows 10 on Windows 11, so the build number decides.
    product = "Windows 11" if version.build >= 22000 else "Windows %d" % version.major
    path = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"
    release = _registry_value(path, "DisplayVersion") or _registry_value(path, "ReleaseId")
    revision = _registry_value(path, "UBR")
    build = "build %d" % version.build + (".%d" % revision if isinstance(revision, int) else "")
    return " ".join(part for part in (product, str(release) if release else "", build) if part)


def windows_cpu_name():
    """The processor's own name, as the firmware gives it, with its spaces tidied; None where it is not there."""
    name = _registry_value(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
    return " ".join(str(name).split()) if name else None


def windows_memory_gb():
    """The physical memory in GiB, rounded to a tenth, from `GlobalMemoryStatusEx`; None where the call fails."""

    class Status(ctypes.Structure):
        _fields_ = [
            ("dwLength", ctypes.c_ulong),
            ("dwMemoryLoad", ctypes.c_ulong),
            ("ullTotalPhys", ctypes.c_ulonglong),
            ("ullAvailPhys", ctypes.c_ulonglong),
            ("ullTotalPageFile", ctypes.c_ulonglong),
            ("ullAvailPageFile", ctypes.c_ulonglong),
            ("ullTotalVirtual", ctypes.c_ulonglong),
            ("ullAvailVirtual", ctypes.c_ulonglong),
            ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
        ]

    status = Status()
    status.dwLength = ctypes.sizeof(Status)
    try:
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return None
    except (AttributeError, OSError):
        return None
    return round(status.ullTotalPhys / 2**30, 1)


def windows_machine():
    """`{"os", "machine", "chip", "memory_gb"}` of this Windows computer, the keys that `machine_info` fills elsewhere."""
    architecture = os.environ.get("PROCESSOR_ARCHITEW6432") or os.environ.get("PROCESSOR_ARCHITECTURE")
    return {"os": windows_name(), "machine": architecture or "unknown", "chip": windows_cpu_name(), "memory_gb": windows_memory_gb()}
