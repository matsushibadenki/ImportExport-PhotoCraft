"""Load the packaged bridge using the same UTF-8 ABI as ExtendScript."""
from pathlib import Path
import ctypes as c
import sys
from urllib.parse import quote, unquote

class TaggedData(c.Structure):
    _fields_ = [("value", c.c_void_p), ("tag", c.c_int32), ("reserved", c.c_int32)]

plugin_name = "ImportExport-PhotoCraft"
root = Path(__file__).resolve().parents[1]
dist = root / "dist"
if sys.platform == "win32":
    library = dist / "windows" / plugin_name / f"{plugin_name}.dll"
else:
    library = dist / plugin_name / f"{plugin_name}.bundle" / "Contents/MacOS" / plugin_name
lib = c.CDLL(str(library))
lib.ESFreeMem.argtypes = [c.c_void_p]
lib.ESFreeMem.restype = None

def run(request):
    data = c.create_string_buffer(request.encode())
    arg = TaggedData(c.addressof(data), 4, 0)
    out = TaggedData()
    assert lib.pcRun(c.byref(arg), 1, c.byref(out)) == 0 and out.tag == 4
    try:
        return c.string_at(out.value).decode()
    finally:
        lib.ESFreeMem(out.value)

reply = run("temp")
assert reply.startswith("OK\n"), reply
directory = Path(unquote(reply.splitlines()[1]))
assert directory.name.startswith("ImportExport-PhotoCraft-")
transfer = directory / "transfer.psd"
try:
    source = root / "samples/Orbit.pcraft"
    reply = run("\n".join(("open", quote(str(source)), quote(str(directory)))))
    assert reply.startswith("OK\n"), reply
    with transfer.open("rb") as psd:
        assert psd.read(6) == b"8BPS\x00\x01"
finally:
    transfer.unlink(missing_ok=True)
    directory.rmdir()
assert run("bad input").startswith("ERROR\n")
print("Bridge OK")
