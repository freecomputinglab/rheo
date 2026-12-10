#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "build-dir")

= Build directory  

Rheo produces outputs in a simple directory structure with one subdirectory for each kind of output.
By default, Rheo produces all outputs (PDF, HTML, and EPUB) in a `build` directory inside the project directory:

```
build/
├── epub
│   └── blog_post.epub
├── html
│   ├── portable_epubs.html
│   └── style.css
└── pdf
    └── portable_epubs.pdf
```

A `build_dir` set in `rheo.toml` is relative to the project directory, the one that holds `rheo.toml`.
A `--build-dir` flag is relative to wherever you run the command.
Changing the #link(<content-dir>)[content directory] does not move the build directory.

= Configuration 
== CLI flag 
You can specify a build directory with either the `compile` or `watch` commands:

```bash
rheo compile path/to/project --build-dir path/to/build
```

The flag overrides any `build_dir` in `rheo.toml`.

== `rheo.toml` 
The build directory is specified at the top level of the `rheo.toml`:

```toml
build_dir = "custom_build_directory"
```
