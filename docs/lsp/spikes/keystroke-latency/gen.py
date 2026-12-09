#!/usr/bin/env python3
"""Generate a synthetic rheo project: gen.py <dir> <pages>.

Pages are content/sec-<s>/page-<nnn>.typ, ten per directory, each with a
title, three headings, a paragraph, and a link to the next page's canonical
label, so the bundle child has real cross-page labels to resolve.
"""
import os
import sys

out, n = sys.argv[1], int(sys.argv[2])
os.makedirs(os.path.join(out, "content"), exist_ok=True)
open(os.path.join(out, "rheo.toml"), "w").write('version = "0.6.4"\nformats = ["html"]\n')
handles = [f"sec-{i // 10:02d}:page-{i:03d}" for i in range(n)]
for i, h in enumerate(handles):
    path = os.path.join(out, "content", *h.split(":")) + ".typ"
    os.makedirs(os.path.dirname(path), exist_ok=True)
    nxt = handles[(i + 1) % n]
    body = [f'#set document(title: "Page {i}")', f"= Page {i}", ""]
    for s in range(3):
        body += [f"== Section {s}", "",
                 "Lorem ipsum dolor sit amet, consectetur adipiscing elit. " * 4, ""]
    body += [f"See #link(<{nxt}>)[the next page].", ""]
    open(path, "w").write("\n".join(body))
