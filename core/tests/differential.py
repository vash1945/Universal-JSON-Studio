#!/usr/bin/env python3
"""Bandingkan validator dengan modul json Python pada input termutasi."""
import json, os, random, subprocess, sys, tempfile

BIN = sys.argv[1] if len(sys.argv) > 1 else "target/release/ujs-core"
SEEDS = [b'{"a":[1,-2.5e+3,0,true,false,null,"x\\n\\u00e9"],"b":{}}',
         '[{"é😀":""},[],10.5E-2]'.encode(), b' "s" ', b'-0']
ALPHA = b'{}[]:,"\\ \n\t0123456789.eE+-truefalsnu\x00\x80\xc3\xa9\xed\xa0\xf4'

def reject(_):
    raise ValueError("bukan JSON standar")

def oracle(b):
    try:
        json.loads(b.decode("utf-8"), parse_constant=reject)
        return True
    except ValueError:
        return False

random.seed(1)
path = os.path.join(tempfile.mkdtemp(), "f.json")
N = 5000
valid = 0
for n in range(N):
    b = bytearray(random.choice(SEEDS))
    for _ in range(random.randint(1, 3)):
        i = random.randrange(len(b) + 1)
        op = random.randrange(3)
        if op == 0: b.insert(i, random.choice(ALPHA))
        elif op == 1: del b[i:i+1]
        else: b[i:i+1] = bytes([random.choice(ALPHA)])
    open(path, "wb").write(b)
    got = subprocess.run([BIN, "scan", path], capture_output=True).returncode == 0
    want = oracle(bytes(b))
    if got != want:
        sys.exit(f"BEDA: {bytes(b)!r} core={got} python={want}")
    valid += want
print(f"{N} kasus cocok ({valid} valid, {N-valid} invalid)")
