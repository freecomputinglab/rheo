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

perf-watch *args:
  scripts/perf/watch-bench.sh {{args}}

perf-cold *args:
  scripts/perf/cold-bench.sh {{args}}
# Tags main on Tangled as the version in Cargo.toml and offers to push it.
tag-release *args:
  scripts/tag-release.sh {{args}}
