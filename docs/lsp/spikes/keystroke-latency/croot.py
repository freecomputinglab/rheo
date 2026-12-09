#!/usr/bin/env python3
"""croot.py <project> <out>: a `content/` tree for RheoProject::open, which
hardcodes `<root>/content` and reads no rheo.toml. Symlinks every .typ under
<project> that rheo.toml's [spine] exclude (and the prelude) would not drop,
approximating globset `**` with fnmatch `*`, which also crosses `/`."""
import fnmatch, os, sys, tomllib
proj, out = sys.argv[1], sys.argv[2]
cfg = tomllib.load(open(os.path.join(proj, "rheo.toml"), "rb")).get("spine", {})
pats = [p.replace("**", "*") for p in cfg.get("exclude", [])] + [cfg.get("prelude", "")]
for dirpath, dirs, files in os.walk(proj, followlinks=True):
    dirs[:] = [d for d in dirs if d != "build"]
    for f in files:
        rel = os.path.relpath(os.path.join(dirpath, f), proj)
        if f.endswith(".typ") and not any(fnmatch.fnmatch(rel, p) for p in pats):
            dst = os.path.join(out, "content", rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            os.symlink(os.path.realpath(os.path.join(dirpath, f)), dst)
