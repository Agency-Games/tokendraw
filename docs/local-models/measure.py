"""Time llama-server requests for docs/local-models.md; run.sh samples the power.

Usage: python3 -I measure.py OUT_DIR

Expects llama-server on 127.0.0.1:$PORT (default 18080) with the model
loaded, and $CORPUS naming a text file to cut prompts from. Writes
OUT_DIR/events.jsonl: one line per idle window, block or request, with
Unix start and end times and the server's own timings. Each test runs
once unmeasured (rep -1), then REPS times.
"""

import json
import os
import sys
import time
import urllib.request

OUT = sys.argv[1]
URL = f"http://127.0.0.1:{os.environ.get('PORT', '18080')}"
REPS = 5
events = open(os.path.join(OUT, "events.jsonl"), "a", buffering=1)


def log(**kw):
    events.write(json.dumps(kw) + "\n")


def post(path, body):
    req = urllib.request.Request(URL + path, data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=3600) as r:
        return json.load(r)


corpus = post("/tokenize", {"content": open(os.environ["CORPUS"]).read()})["tokens"]


def window(n, offset):
    start = (offset * 7919) % (len(corpus) - n)
    return corpus[start:start + n]


def request(test, rep, prompt, n_predict, cache):
    t0 = time.time()
    r = post("/completion", {"prompt": prompt, "n_predict": n_predict, "cache_prompt": cache,
                             "ignore_eos": True, "temperature": 0})
    t1 = time.time()
    log(kind="request", test=test, rep=rep, start=t0, end=t1, timings=r["timings"],
        tokens_cached=r.get("tokens_cached"))


def block(test, rep, n_prompt, offset):
    """Back-to-back fresh prompts filling at least 5 s, since the board's power reading lags."""
    t0 = time.time()
    timings = []
    while time.time() - t0 < 5:
        offset += 1
        r = post("/completion", {"prompt": window(n_prompt, offset), "n_predict": 1,
                                 "cache_prompt": False, "temperature": 0})
        timings.append(r["timings"])
    log(kind="block", test=test, rep=rep, start=t0, end=time.time(), timings=timings)
    return offset


def idle(name, seconds):
    t0 = time.time()
    time.sleep(seconds)
    log(kind="idle", test=name, start=t0, end=time.time())


idle("idle_loaded", 60)
offset = 0
for test, n_prompt in [("pp4096", 4096), ("pp16384", 16384)]:
    for rep in range(-1, REPS):
        offset = block(test, rep, n_prompt, offset)
        time.sleep(3)
for test, depth in [("tg1024@0", 1), ("tg1024@16384", 16384)]:
    for rep in range(-1, REPS):
        offset += 1
        request(test, rep, window(depth, offset), 1024, False)
        time.sleep(3)
for rep in range(-1, REPS):
    offset += 1
    context = window(16384, offset)
    post("/completion", {"prompt": context, "n_predict": 1, "cache_prompt": True})
    time.sleep(3)
    request("call_cached_16384+1024+256", rep, context + window(1024, offset + 1000), 256, True)
    time.sleep(3)
idle("idle_loaded_end", 60)
