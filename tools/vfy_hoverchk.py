#!/usr/bin/env python3
"""vfyK_hoverchk.py — is each hover capture really a hover?

Compares each hover frame against the resting editor frame on the SAME side,
and prints the md5 of every frame.  A hover that is secretly its resting frame
shows md5-identical and mean 0.000.
"""
import hashlib
import subprocess
import sys

N = "/tmp/keep-shot/vfyK-native-r250"
W = "/tmp/keep-shot/vfyK-web-k-r240"

FRAMES = [
    ("pin", f"{N}/61-head-pin-hover.png", f"{W}/head-pin-hover.png"),
    ("fav", f"{N}/62-head-fav-hover.png", f"{W}/head-fav-hover.png"),
    ("archive", f"{N}/63-head-archive-hover.png", f"{W}/head-archive-hover.png"),
    ("color", f"{N}/64-head-color-hover.png", f"{W}/head-color-hover.png"),
    ("copy", f"{N}/65-head-copy-hover.png", f"{W}/head-copy-hover.png"),
    ("trash", f"{N}/66-head-trash-hover.png", f"{W}/head-trash-hover.png"),
]


def md5(p):
    h = hashlib.md5()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


print("=== native: hover vs the resting editor-open frame ===")
rest_n = f"{N}/60-editor-open.png"
# the web's resting equivalent for the editor pane is the editor reference
rest_w = "/tmp/keep-shot/vfy-webeditor-r1/10-editor.png"
for name, hov, _ in FRAMES:
    d = md5(hov)
    r = subprocess.run([sys.executable, "/tmp/gcmp.py", hov, rest_n,
                        f"native {name}"], capture_output=True, text=True)
    first = r.stdout.strip().splitlines()[0] if r.stdout.strip() else "ERR"
    print(f"  {name:8s} md5={d}  {first}")

print("=== web: hover vs the resting editor reference ===")
for name, _, hov in FRAMES:
    d = md5(hov)
    r = subprocess.run([sys.executable, "/tmp/gcmp.py", hov, rest_w,
                        f"web {name}"], capture_output=True, text=True)
    first = r.stdout.strip().splitlines()[0] if r.stdout.strip() else "ERR"
    print(f"  {name:8s} md5={d}  {first}")
print("VFYK_HOVERCHK_DONE")