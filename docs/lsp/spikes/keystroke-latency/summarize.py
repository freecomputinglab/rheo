#!/usr/bin/env python3
"""Print the tables in keystroke-latency.md from logs/: median and worst
(and count) per op for the bench JSONL, and per child for drive.py logs."""
import glob, json, os, statistics, sys

logs = os.path.join(os.path.dirname(os.path.abspath(__file__)), "logs")
labels = sys.argv[1:] or ["small", "medium", "rookery"]

print("| project | op | n | median ms | worst ms |\n|---|---|---|---|---|")
for label in labels:
    for kind in ("analyzer", "inline"):
        path = os.path.join(logs, f"{label}.{kind}.jsonl")
        if not os.path.exists(path):
            continue
        ops = {}
        for line in open(path):
            if line.startswith("{"):
                d = json.loads(line)
                ops.setdefault(d["op"], []).append(d["ms"])
        for op, ms in ops.items():
            print(f"| {label} | `{op}` | {len(ms)} | {statistics.median(ms):.2f} | {max(ms):.2f} |")

print("\n| project | child | n | median ms | worst ms | best ms | warm-up ms | statuses | idle compiles |\n|---|---|---|---|---|---|---|---|---|")
for label in labels:
    for child in ("page", "bundle"):
        path = os.path.join(logs, f"{label}.{child}.log")
        if not os.path.exists(path):
            continue
        last = [l for l in open(path) if l.startswith("{")]
        if not last:
            print(f"| {label} | {child} | (no summary) |")
            continue
        d = json.loads(last[-1])
        print(f"| {label} | {child} | {d.get('n')} | {d.get('median_ms')} | {d.get('worst_ms')} | "
              f"{d.get('best_ms')} | {d.get('first_compile_ms')} | {', '.join(d.get('statuses', []))} | "
              f"{d.get('idle_compiles')} |")
