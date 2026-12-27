#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "package-namespaces")

= Namespaces

A package import names a namespace, as in `@rheo/tooltip:0.1.0`.
By default, `@rheo/...` imports resolve from rheo's built-in releases host, `releases.ohrg.org`, where `rheo` publishes its packages.
Every other namespace resolves from Typst Universe as usual.

A `[packages.<namespace>]` table in `rheo.toml` changes where one namespace is fetched from:

```toml
[packages.rookery]
releases = "freecomputinglab/rookery"

[packages.rheo]
repo = "https://tangled.org/fcl.ohrg.org/rheo"
subdir = "packages"
branch = "main"

[packages.demo]
path = "../pkgs"
```

The key must be a valid Typst identifier, since it appears in imports as `@<namespace>/name:1.0.0`.
Set exactly one of `releases`, `repo` or `path` per namespace.
Switching a project between them is an explicit edit, not a precedence rule.

== `releases`

`releases` fetches packages from a releases host.
The shorthand `releases = "<owner>/<repo>"`, recognised by having no URL scheme, expands to that GitHub repository's release downloads.
For any other forge, give a full URL template that contains both `{name}` and `{version}`.

Each package is a release asset named `<name>-<version>.tar.gz` under the tag `<name>-<version>`.
Downloads are cached under `rheo/releases` in your user cache directory, keyed by host, rather than in Typst's shared package cache.
A copy placed by hand in the Typst cache does not shadow a configured releases namespace.
Use `path` for that.

== `repo`

`repo` fetches packages from a git repository.
It takes any URL that `git` accepts: https, ssh or a local path.

Select the ref with `branch` (default `main`), `tag` or `rev`.
If you set more than one, `rev` wins over `tag`, and `tag` over `branch`, and rheo warns about the ones that lost.

`subdir` is a path prefix inside the repository, empty by default.
With it, `@<namespace>/<name>:<version>` lives at `<subdir>/<name>/<version>/` (Typst's layout) or at `<subdir>/<name>/`, holding the version its `typst.toml` declares. The versioned directory wins when both exist.
Checkouts are cached under your user cache directory.

== `path`

`path` reads packages from a directory on disk.
The directory holds `<name>/<version>/` package trees, or flat `<name>/` directories holding the version their `typst.toml` declares.

```toml
[packages.demo]
path = "../pkgs"
```

A relative `path` resolves against the directory of `rheo.toml`.
`subdir` still applies, but `branch`, `tag` and `rev` are not allowed.

Rheo reads the directory in place, with no git and no cache.
An edit to a package shows up on the very next build, and `rheo watch` watches the directory too.

A `path` is machine-local.
Rheo has no local-override config file, so flip it on your own checkout and flip it back before committing.

== Clearing the cache

`rheo clean <path> --packages` also deletes the cached repository checkouts for the project's `[packages]` namespaces.
Do not run it during a build.
