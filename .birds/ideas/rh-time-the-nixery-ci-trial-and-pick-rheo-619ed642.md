---
id: rh-time-the-nixery-ci-trial-and-pick-rheo-619ed642
short-id: '61'
title: Time the nixery ci trial and pick rheo's CI engine
created-at: 2026-12-10T19:55:50+01:00
priority: 1
labels:
- tangled-migration-ci-speed
- human
deps: []
closed: true
closed-at: 2026-12-10T21:19:18+01:00
---
**Human bird.** Only the hosted spindle shows run times, and the trial runs on a pull request.

Repo: rheo (`/home/lox/code/_tangled/rheo`).

## Goal

One engine for rheo's CI, chosen by measured wall time: `ci.yml` (microvm, `image: nixos`) or its trial copy
`ci-nixery.yml` (nixery). Afterwards exactly one of the two files is left.

## Where it stands (2026-12-10)

- compat is folded into `ci.yml` as its last step; `compat.yml` is gone.
- `.tangled/workflows/ci-nixery.yml` runs the same five steps on nixery, on pull requests into `main` and by hand
  only. Its header lists how it differs from `ci.yml`.
- It passes in a local sandbox built to imitate a nixery image (packages linked into `/`, nothing else from the
  host): toolchain 23s, fmt 0s, clippy 39s, tests 52s, compat 17s on a warm cache. The sandbox found two
  problems, both fixed in the file: HTTPS needed `SSL_CERT_FILE`, and Rust's `rust-lld` wrapper needs
  `/usr/bin/env`, which each compile step now creates.
- Unconfirmed against the real nixery: that it links packages into `/` (which `/lib/pkgconfig` and `/etc/ssl` rely
  on), and that it accepts `openssl.dev` as a dependency name. If the first run fails on either, fix the paths
  in `environment:` from what the log shows.

## Steps

1. Push `main`, then open a pull request into `main` on Tangled with any small change. Both workflows run.
2. The first nixery run is cold (cache entries are per engine); re-run it once if it times out.
3. Compare the wall time of `ci` against `ci-nixery` on two or three warm runs.
4. Decide. Nixery faster by a margin worth its extra moving parts: replace `ci.yml`'s body with
   `ci-nixery.yml`'s, with the `when:` block taken from `ci.yml` so it runs on push to `main` too, and delete
   `ci-nixery.yml`. Otherwise delete `ci-nixery.yml`.

**Done when** the decision and the timings are written here and only one CI workflow is left.

## Decision (operator, 2026-12-10)

**nixery.** On PR #1 round v2 (`945e87dd`, an approved run, so both cold with no cache) `ci-nixery` passed
and microvm `ci` timed out at 15 minutes. No warm comparison was made. `ci.yml` now runs on nixery with the
trial's steps and settings; `ci-nixery.yml` is deleted. The real nixery image needed the same fixes as the
local sandbox, plus `CARGO_PROFILE_DEV_DEBUG: line-tables-only` (linking the test binaries with full debug info
was OOM-killed, exit 137). Release and packages workflows stay on microvm.

