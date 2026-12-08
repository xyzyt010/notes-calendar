#!/usr/bin/env python3
"""vfyK_full.py <round> — every surface, one round, canonical comparer."""
import subprocess
import sys

R = sys.argv[1]
CMP = "/tmp/gcmp.py"
PAIRS = [
    ("login-gate      ", f"/tmp/keep-shot/login3x-r{R}/10-login.png", "/tmp/keep-shot/webloginfocus/web-login-gate.png"),
    ("wrong-password  ", f"/tmp/keep-shot/login3x-r{R}/11-login-error.png", "/tmp/keep-shot/webloginfocus/web-login-wrong.png"),
    ("unlock-board    ", f"/tmp/keep-shot/login3x-r{R}/20-app.png", "/tmp/keep-shot/webcap-r300/web-view-all.png"),
    ("lock-re-gate    ", f"/tmp/keep-shot/login3x-r{R}/30-login-again.png", "/tmp/keep-shot/webloginfocus/web-login-gate.png"),
    ("view all-notes  ", f"/tmp/keep-shot/views-r{R}/00-notes.png", "/tmp/keep-shot/webcap-r300/web-view-all.png"),
    ("view pinned     ", f"/tmp/keep-shot/views-r{R}/01-pinned.png", "/tmp/keep-shot/webcap-r300/web-view-pinned.png"),
    ("view favorites  ", f"/tmp/keep-shot/views-r{R}/02-favorites.png", "/tmp/keep-shot/webcap-r300/web-view-favorites.png"),
    ("view archive    ", f"/tmp/keep-shot/views-r{R}/03-archive.png", "/tmp/keep-shot/webcap-r300/web-view-archive.png"),
    ("view trash      ", f"/tmp/keep-shot/views-r{R}/04-trash.png", "/tmp/keep-shot/webcap-r300/web-view-trash.png"),
    ("card-hover      ", f"/tmp/keep-shot/states2-r{R}/20-card-hover.png", "/tmp/keep-shot/webhover-r64/web-hover-card.png"),
    ("sidebar-toggled ", f"/tmp/keep-shot/states2-r{R}/40-toggled.png", "/tmp/keep-shot/webcap-r300/web-toggled.png"),
    ("compact-900px   ", f"/tmp/keep-shot/states2-r{R}/50-compact.png", "/tmp/keep-shot/webcap-r300/web-compact.png"),
    ("editor-open-note", f"/tmp/keep-shot/vfy-editor-r{R}/10-editor.png", "/tmp/keep-shot/vfy-webeditor-r1/10-editor.png"),
]

print(f"===== round {R} =====")
for label, na, nb in PAIRS:
    r = subprocess.run([sys.executable, CMP, na, nb, label.strip()],
                       capture_output=True, text=True)
    for line in r.stdout.strip().splitlines():
        print("  " + line)
    if r.returncode != 0:
        print("  ERR", r.stderr.strip()[-200:])
print("VFYK_FULL_DONE")