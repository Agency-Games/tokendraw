"""Energy per test of a run.sh measurement and the per-call parameters fitted to it.

Usage: python3 -I analyze.py RUN_DIR [TASK_DIR]

Energy is the trapezoidal integral of nvidia-smi's power.draw.instant over
a window; power.draw is averaged over about a second and lags short
requests. Raw is everything the board drew; net subtracts the mean draw of
the idle window with the model loaded over the same duration. TASK_DIR,
if given, holds power.csv, power.tz and the Unix times idle.start,
idle.end, task.start and task.end of an agent run; its energy is
integrated the same way, from its start until TAIL_SECONDS after it ends,
since the board finishes the last call and settles to idle after the
client has exited. Prints the results as JSON.
"""

import bisect
import csv
import datetime
import json
import os
import statistics
import sys

FIELD = "power.draw.instant [W]"
TAIL_SECONDS = 5


def read(directory, name):
    with open(os.path.join(directory, name)) as f:
        return f.read().strip()


def trace(directory):
    offset = datetime.datetime.strptime(read(directory, "power.tz"), "%z").tzinfo
    samples = []
    with open(os.path.join(directory, "power.csv")) as f:
        for row in csv.DictReader(f, skipinitialspace=True):
            t = datetime.datetime.strptime(row["timestamp"], "%Y/%m/%d %H:%M:%S.%f")
            samples.append((t.replace(tzinfo=offset).timestamp(), float(row[FIELD].split()[0])))
    return samples


def power_at(samples, t):
    i = bisect.bisect_left(samples, (t,))
    (ta, wa), (tb, wb) = samples[max(i - 1, 0)], samples[min(i, len(samples) - 1)]
    return wa if tb == ta else wa + (wb - wa) * (t - ta) / (tb - ta)


def energy(samples, t0, t1):
    # The window's ends fall between samples, so their power is interpolated.
    inside = samples[bisect.bisect_right(samples, (t0, float("inf"))):bisect.bisect_left(samples, (t1,))]
    points = [(t0, power_at(samples, t0)), *inside, (t1, power_at(samples, t1))]
    return sum((b[0] - a[0]) * (a[1] + b[1]) / 2 for a, b in zip(points, points[1:]))


def mean_power(samples, t0, t1):
    return energy(samples, t0, t1) / (t1 - t0)


def tests(run, samples, idle):
    per_test = {}
    with open(os.path.join(run, "events.jsonl")) as f:
        events = [json.loads(line) for line in f]
    for e in events:
        if e["kind"] == "idle" or e["rep"] < 0:
            continue
        if e["kind"] == "block":
            t0, t1 = e["start"], e["end"]
            prompt_n = sum(t["prompt_n"] for t in e["timings"])
            predicted_n = len(e["timings"])
            per_token = prompt_n
        else:
            t = e["timings"]
            prompt_n, predicted_n = t["prompt_n"], t["predicted_n"]
            t0, t1 = e["start"], e["end"]
            per_token = 1
            if e["test"].startswith("tg"):
                # Generation only: the last predicted_ms of the request.
                t0 = t1 - t["predicted_ms"] / 1000
                per_token = predicted_n
        raw = energy(samples, t0, t1)
        net = raw - idle * (t1 - t0)
        per_test.setdefault(e["test"], []).append(
            {"seconds": t1 - t0, "raw_j": raw, "net_j": net, "raw_j_per_token": raw / per_token,
             "net_j_per_token": net / per_token, "prompt_n": prompt_n, "predicted_n": predicted_n})
    return {name: {k: statistics.median(r[k] for r in reps) for k in reps[0]} | {"reps": len(reps)}
            for name, reps in per_test.items()}


def fit(summary, kind):
    # Per prompt token of an N-token prompt: b_in + a_p * N / 2.
    pp4, pp16 = summary["pp4096"][kind], summary["pp16384"][kind]
    a_p = (pp16 - pp4) / ((16384 - 4096) / 2)
    b_in = pp4 - a_p * 2048
    # Per token of 1,024 generated after d tokens: b_out + a_d * (d + 512).
    tg0, tg16 = summary["tg1024@0"][kind], summary["tg1024@16384"][kind]
    a_d = (tg16 - tg0) / (16384 - 1)
    b_out = tg0 - a_d * (1 + 512)
    return {"a_p_uj_per_pair": a_p * 1e6, "a_d_uj_per_pair": a_d * 1e6,
            "b_in_j_per_token": b_in, "b_out_j_per_token": b_out}


def per_call(p, cached, new, out):
    return (p["a_p_uj_per_pair"] * 1e-6 * new * (cached + new / 2)
            + p["a_d_uj_per_pair"] * 1e-6 * out * (cached + new + out / 2)
            + p["b_in_j_per_token"] * new + p["b_out_j_per_token"] * out)


def main():
    run = sys.argv[1]
    samples = trace(run)
    with open(os.path.join(run, "events.jsonl")) as f:
        idle_events = {e["test"]: e for e in map(json.loads, f) if e["kind"] == "idle"}
    idle = mean_power(samples, idle_events["idle_loaded"]["start"], idle_events["idle_loaded"]["end"])
    summary = tests(run, samples, idle)
    fits = {kind: fit(summary, f"{kind}_j_per_token") for kind in ("net", "raw")}
    call = summary["call_cached_16384+1024+256"]
    result = {
        "power_field": FIELD,
        "idle_unloaded_w": mean_power(samples, float(read(run, "idle_unloaded.start")),
                                      float(read(run, "idle_unloaded.end"))),
        "idle_loaded_w": idle,
        "idle_loaded_end_w": mean_power(samples, idle_events["idle_loaded_end"]["start"],
                                        idle_events["idle_loaded_end"]["end"]),
        "tests": summary,
        "fit": fits,
        "cached_call_check": {
            kind: {"formula_j": per_call(fits[kind], 16384, call["prompt_n"], call["predicted_n"]),
                   "measured_j": call[f"{kind}_j"]} for kind in fits},
    }
    if len(sys.argv) > 2:
        task = sys.argv[2]
        task_samples = trace(task)
        t = {name: float(read(task, name)) for name in ("idle.start", "idle.end", "task.start", "task.end")}
        task_idle = mean_power(task_samples, t["idle.start"], t["idle.end"])
        raw = energy(task_samples, t["task.start"], t["task.end"] + TAIL_SECONDS)
        seconds = t["task.end"] + TAIL_SECONDS - t["task.start"]
        result["agent_task"] = {"idle_loaded_w": task_idle, "seconds": seconds,
                                "raw_wh": raw / 3600, "net_wh": (raw - task_idle * seconds) / 3600}
    print(json.dumps(result, indent=1))


main()
