#!/usr/bin/env python3
"""Print the app-lock verifier in the app's own format:
PBKDF2-SHA256(600k) over the 16-byte salt a1b2c3d4e5f60718293a4b5c6d7e8f90,
AES-256-GCM of "yellod-app-lock", serialised as v1.<b64 iv>.<b64 ct>.
The salt in config.json must be the same hex string."""
import base64
import os
import sys

from cryptography.hazmat.primitives.ciphers.aead import AESGCM

pw = sys.argv[1].encode()
salt = bytes.fromhex("a1b2c3d4e5f60718293a4b5c6d7e8f90")
key = __import__("hashlib").pbkdf2_hmac("sha256", pw, salt, 600_000)[:32]
iv = os.urandom(12)
ct = AESGCM(key).encrypt(iv, b"yellod-app-lock", None)
print("v1." + base64.b64encode(iv).decode() + "." + base64.b64encode(ct).decode())