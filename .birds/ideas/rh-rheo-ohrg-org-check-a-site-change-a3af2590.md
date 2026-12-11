---
id: rh-rheo-ohrg-org-check-a-site-change-a3af2590
short-id: a3a
title: 'rheo.ohrg.org: check a site change deploys via the mirror'
created-at: 2026-12-10T17:05:23+01:00
priority: 2
labels:
- tangled-migration-pages-deploy-check
- human
deps:
- blocked-by:rheo.ohrg.org-bump-the-docs-version-to-0-6-4-6450bed8
closed: true
closed-at: 2026-12-11T12:18:41+01:00
---
**Human bird.** Needs the Cloudflare dashboard.

## Problem

rheo.ohrg.org should build on Cloudflare Pages (`rheo-ohrg-org`) from `site/` of the GitHub mirror
`github.com/freecomputinglab/rheo` (retired bird "rheo.ohrg.org: Pages builds from the rheo mirror"). That bird's
"done when" (a `site/` commit on Tangled reaching rheo.ohrg.org) was never observed: the only commit touching
`site/` is the fold itself (`4f1e0db1`, 2026-12-10 13:02), made before the mirror and the Pages switch. The live
site is identical whichever repo built it, so it proves nothing.

## Method

1. Land a real `site/` change. Ready-made: the bird "Bump the docs version to 0.6.4"
   (`rheo.ohrg.org-bump-the-docs-version-to-0-6-4-6450bed8`, in this same tracker and a blocker of this bird, so it
   has landed before you start), which changes the `version = "0.4.0"` the home page tells readers to write.
2. Push rheo's `main`. Check the mirror ran (`mirror.yml` green) and GitHub's `main` carries the change.
3. Cloudflare → Workers & Pages → `rheo-ohrg-org` → Deployments: a new production deployment from
   `freecomputinglab/rheo`, root `site`, for that commit.
4. https://rheo.ohrg.org shows the new version string.

If no deployment appears: the project still watches the old repo, or the build watch paths miss `site/`. Fix per
the retired bird's Method.

**Done when.** Step 4 holds. Write the deployment id or commit here.
## Done, 2026-12-11

Observed rather than staged. Cloudflare Pages `rheo-ohrg-org` deployed at 2026-12-10T18:56Z from
`github.com/freecomputinglab/rheo` (mirror banner commit `2b799d3`, root `site/`, `bash build.sh`, rheo v0.6.4,
27 pages). The newest `site/` commits on Tangled's main at that time were from 19:14 +01:00 ("Documents package
namespaces and how the Packages page resolves them", "Documents the [marrow] table, marrow positions and the
metadata helpers"), and both are live: https://rheo.ohrg.org/package-namespaces answers 200 and the Marrow page
describes prologues. Later pushes to main that did not touch `site/` (20:00-21:19 +01:00) started no deployment,
so the project rebuilds only on `site/` changes.
