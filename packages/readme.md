# Rheo packages

A collection of [Rheo](https://rheo.ohrg.org) packages.

## Installation

These packages live in `packages/` of the rheo repo, `https://tangled.org/fcl.ohrg.org/rheo`. Clone rheo, then link its `packages/` directory into your Typst package cache as the `rheo` namespace:

```sh
git clone https://tangled.org/fcl.ohrg.org/rheo
ln -s "$PWD/rheo/packages" "$(typst info 2>&1 | grep 'Package cache path' | awk '{print $NF}')/rheo"
```

Run `typst info` to see your package cache path.

## Usage

Once you have cloned rheo and linked `packages/` as per above, you can import these packages through the `@rheo` namespace in any Typst file.

```typ
#import "@rheo/slides:0.1.1": template, slide
```

`@rheo/sitemap` also ships spine-derived views (`sitemap`, `blogfeed`,
`sidebar`) built on one shared spine walk.
