"""Run by package.ps1 with the bundled Python: loads every package that has compiled parts
and checks that the C++ runtime they use is the bundled one. A build machine has its own
copy in System32, which would hide a missing file that a new PC doesn't have."""
import ctypes
import sys
from ctypes import wintypes
from pathlib import Path

import av  # noqa: F401
import ctranslate2  # noqa: F401
import faster_whisper  # noqa: F401
import imagehash  # noqa: F401
import lxml.etree  # noqa: F401
import numpy  # noqa: F401
import onnxruntime  # noqa: F401
import PIL._imaging  # noqa: F401
import pydantic_core  # noqa: F401
import scipy.fftpack  # noqa: F401
import tokenizers  # noqa: F401

k32, psapi = ctypes.WinDLL("kernel32"), ctypes.WinDLL("psapi")
k32.GetCurrentProcess.restype = wintypes.HANDLE
psapi.EnumProcessModules.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.HMODULE),
                                     wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)]
k32.GetModuleFileNameW.argtypes = [wintypes.HMODULE, wintypes.LPWSTR, wintypes.DWORD]
mods, need = (wintypes.HMODULE * 2048)(), wintypes.DWORD()
if not psapi.EnumProcessModules(k32.GetCurrentProcess(), mods, ctypes.sizeof(mods), ctypes.byref(need)):
    sys.exit("Couldn't list the loaded files.")
home = Path(sys.prefix).resolve()
runtime = ("msvcp140", "vcruntime140", "concrt140", "vcomp140", "vcamp140")
seen, outside = [], []
for mod in mods[:need.value // ctypes.sizeof(wintypes.HMODULE)]:
    buf = ctypes.create_unicode_buffer(1024)
    k32.GetModuleFileNameW(mod, buf, 1024)
    path = Path(buf.value)
    if path.name.lower().startswith(runtime):
        seen.append(path.name.lower())
        if home not in path.resolve().parents:
            outside.append(str(path))
print("C++ runtime files in use:", ", ".join(sorted(seen)))
if outside:
    sys.exit("These come from this PC, not from the app: " + ", ".join(outside))
