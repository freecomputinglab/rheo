#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "inputs")

= Inputs

Typst has no access to the environment it runs in: no environment variables, no command-line arguments, nothing but the files in the project and the dictionary #link("https://typst.app/docs/reference/foundations/sys/")[`sys.inputs`].
Rheo lets a project put its own string values into that dictionary, from `rheo.toml` or from the command line, which makes it the one channel through which a build script can parameterise a compile.

== The `[inputs]` table

An `[inputs]` table in `rheo.toml` declares the values every build starts from, so the ordinary build needs no flags at all:

```toml
[inputs]
rookery-exclude = "private"
```

Every value must be a string.
Rheo does no coercion, so a number or a boolean in the table is a config error rather than a value quietly turned into text.

== The `--input` flag

`rheo compile` and `rheo watch` both take `--input KEY=VALUE`, repeatable, to set a key for that one run:

```sh
rheo compile . --input rookery-include=private
```

The flag overrides the table key by key: a key the flag sets takes the flag's value, and every key it leaves alone keeps its value from `[inputs]`.
Rheo splits each flag on its first `=` only, so `--input query=a=b` sets `query` to `a=b`.

To keep whole sets of inputs per build variant, such as a public and a private build of the same source tree, give each variant its own config file with its own `[inputs]` table and choose between them with #link(<rheotoml>)[`--config`].

== Reading inputs in Typst

Read a key with `sys.inputs.at`, giving a default for when it is unset:

```typ
#if sys.inputs.at("draft", default: "false") == "true" [ DRAFT ]
```

A key that neither source sets is absent from the dictionary, not present as an empty string, so reading it with plain field access (`sys.inputs.draft`) fails the build.
Since every value is a string, compare against `"true"` rather than `true`.

Reading `sys.inputs` needs no `#context`, so a template can branch on a key structurally, deciding whether to emit an element at all rather than emitting it and hiding it.

== Naming keys

The keys live in one flat namespace, shared by your project and every package it uses.
A package that reads a key should prefix it with its own name --- `rookery-exclude`, not `exclude` --- so that two packages wanting the same word don't collide.
Rheo doesn't enforce this, and a project can name its own keys however it likes.

The `rheo-` prefix is the exception.
Rheo owns several `sys.inputs` keys of its own (listed on #link(<rheo-context-packages>)[the `rheo-context` page]) and rejects any of them set through `[inputs]` or `--input`, so don't start your own keys with `rheo-`.
