# Testing

Integration tests live in `tests/`, their own Cargo workspace inside this repo.

## Run All Tests (Unit Tests Only)
```bash
cargo test
```
Runs unit tests for all crates in the main repo. Integration tests run from `tests/`.

## Run Individual Test Suites

### Unit Tests (all crates)
```bash
cargo test --lib
```

### Unit Tests (specific crate)
```bash
cargo test --lib -p rheo-core
cargo test --lib -p rheo
```

### Integration Tests (harness)
```bash
cd tests
cargo test --test harness
```
Runs integration tests against example projects and test cases.

### Compat Tests (skip by default)
```bash
cd tests
cargo test --test compat
```
Runs compatibility tests against external Rheo projects (skip immediately unless `RUN_COMPAT_TESTS=1`).

### Compat Tests (actually execute)
```bash
cd tests
RUN_COMPAT_TESTS=1 cargo test --test compat
```
Clones external repos and compiles them (~7 seconds).

## Format-Specific Tests
```bash
cd tests
RUN_HTML_TESTS=1 cargo test --test harness
RUN_PDF_TESTS=1 cargo test --test harness
RUN_EPUB_TESTS=1 cargo test --test harness
```
Only run tests targeting HTML/PDF/EPUB formats respectively.

## CI

The tests and the code change together in one commit, so no branch pairing is needed.
