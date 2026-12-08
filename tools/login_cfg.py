"""Write a config.json with an app lock (salt + verifier from the harness)."""
import json
import sys

data, verifier = sys.argv[1], sys.argv[2]
salt = "a1b2c3d4e5f60718293a4b5c6d7e8f90"
cfg = {"prefs": {
    "layout": "webexact",
    "density": "cozy",
    "sort": "updated",
    "app_lock_salt": salt,
    "app_lock_verifier": verifier,
}}
open(f"{data}/config.json", "w").write(json.dumps(cfg))
print("config written with app lock (salt", salt[:8] + "...)")