#!/usr/bin/env python3
"""Canonical parity fixture, shared by the web-side and native-side captures.

The three timestamps are the deployed app's OWN rows, read from inside the
page's session (fetch /api/notes, 2026-12-02T07:39:25Z). They are stored as
fixed constants rather than computed relative to "now", because a relative
fixture drifts: the web's notes are frozen at their creation instant while
"now" keeps moving, so the card labels diverged the day after the notes were
seeded - the web said "Yesterday" and the native still said "Today, 13:09",
a 16 CSS px wider label on every card of every view. Cost was ~0.05 mean and
~0.11 %px>12, and it grows by a day's worth every day.

Re-read the timestamps with /tmp/webnotes2.py if the deployed notes ever
change; the titles, bodies, pinned flags and colours below are compared
against the same call and must be kept in step.
"""
import uuid

# deployed app rows, verbatim (updated_at)
NOW = [
    "2026-12-02T07:39:25.150687722Z",   # Welcome to Notes   (pinned)
    "2026-12-02T07:39:25.154387314Z",   # Meeting notes      (#5C2B29)
    "2026-12-02T07:39:25.151865878Z",   # Shopping list
]

NOTES = [
    # (title, body, pinned, color) — titles/bodies match the deployed app's
    # three notes exactly (probed from its own /api/notes `preview` field).
    ("Welcome to Notes",
     "# Welcome to Notes\n\nEverything stays on this device.\n\n- **Ctrl+N** new note\n- **[[Shopping list]]** link notes\n\nHappy writing.",
     1, None),
    ("Meeting notes",
     "Roadmap items: ship editor parity, audit settings, verify lightbox.\nSee [[Welcome to Notes]] for context.\nVisit https://example.com/spec for details.",
     0, "#5C2B29"),
    ("Shopping list",
     "- [ ] milk\n- [x] eggs\n- [ ] bread and butter",
     0, None),
]


def ids():
    return [str(uuid.uuid4()) for _ in NOTES]


if __name__ == "__main__":
    for i, (n, ts) in enumerate(zip(NOTES, NOW)):
        print(i, n[0], ts)