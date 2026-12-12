lint:
  cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings

test:
  cargo test --all-targets --all-features

build:
  cargo build

install:
  cargo install --path crates/cli --locked

watch:
  cargo watch -x "build --profile local-dev"

# Serves the documentation site with this checkout's rheo, live-reloading at localhost:3000.
docs:
  BROWSER="${BROWSER:-chromium}" cargo run -- watch site --open

perf-watch *args:
  scripts/perf/watch-bench.sh {{args}}

perf-cold *args:
  scripts/perf/cold-bench.sh {{args}}
# Tags main on Tangled as the version in Cargo.toml and offers to push it.
tag-release *args:
  scripts/tag-release.sh {{args}}
