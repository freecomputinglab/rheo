---
id: rh-release-waits-for-approval-583fbc3a
short-id: '583'
title: release waits for approval
created-at: 2026-12-12T10:38:41+01:00
priority: 10
labels:
- release-approval
deps: []
closed: true
closed-at: 2026-12-12T10:40:48+01:00
---
Operator decision 2026-12-12: a pushed v* tag runs the release as an automatic dry run (all six builds, cargo publish --workspace --dry-run). Publishing (zips to R2, crates to crates.io) waits on a manual approval in the same run, via a GitHub environment `release` with the operator as required reviewer, so the published zips are the ones the dry run built. Touches .github/workflows/release.yml, docs/new-releases.md, CLAUDE.md. VERIFY: actionlint clean; docs say the environment must exist with a required reviewer BEFORE the first tag (GitHub auto-creates a missing environment with no protection, which would publish unapproved).