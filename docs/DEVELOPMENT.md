# Development workflow

## Toolchain

- Channel: stable (see `rust-toolchain.toml`)
- Components: rustfmt, clippy
- Declared MSRV (`rust-version` in Cargo.toml): 1.95
  (matches Bevy 0.19.1 package metadata: `rust-version = "1.95.0"`)
- CI installs and selects the current stable toolchain; MSRV is the minimum
  version the dependency graph claims to support.

## Linux prerequisites (Debian/Ubuntu)

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config \
  libasound2-dev \
  libudev-dev
```

`libwayland-dev` is not required for the current M00 configuration on CI.

Desktop is the only platform verified for M00. Windows and macOS are not yet verified.

## Commands

```bash
cargo run
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo check --locked
```

## Notes

- There are currently zero application tests. CI verifies that the test harness compiles and executes.
- Do not claim gameplay or functional coverage from the empty test suite.
- Keep changes scoped to the active milestone. Read AGENTS.md and the relevant milestone specification before implementing.
- Grok reports evidence; Claude reviews the exact PR head; the owner decides merge.
