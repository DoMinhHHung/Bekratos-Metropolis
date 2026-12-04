# Development workflow

## Toolchain

- Channel: stable (see `rust-toolchain.toml`)
- Components: rustfmt, clippy
- Declared MSRV (`rust-version` in Cargo.toml): 1.95
  (matches Bevy 0.19.1 package metadata: `rust-version = "1.95.0"`)
- CI runs both a floating-stable quality job and a dedicated MSRV job on 1.95.0
  with explicit `cargo +1.95.0` overrides (not `rustup default`).
- Transitive dependency `parlance` is pinned to 0.1.1 in Cargo.lock because
  0.1.2 requires Rust 1.96.

## Linux prerequisites (Debian/Ubuntu)

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config \
  libasound2-dev \
  libudev-dev \
  libwayland-dev
```

Desktop is the only platform verified for M00. Windows and macOS are not yet verified.

## Commands

```bash
cargo run
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo check --locked
```

MSRV verification (must pass on 1.95.0):

```bash
rustup toolchain install 1.95.0 --profile minimal
rustc +1.95.0 --version | grep -F "rustc 1.95.0 "
cargo +1.95.0 check --locked
cargo +1.95.0 test --locked
```

Security gate (RustSec):

```bash
bash scripts/security-gate.sh Cargo.lock .github/audit-informational-baseline.txt
```

## Notes

- There are currently zero application tests. CI verifies that the test harness compiles and executes.
- Do not claim gameplay or functional coverage from the empty test suite.
- Keep changes scoped to the active milestone. Read AGENTS.md and the relevant milestone specification before implementing.
- Grok reports evidence; Claude reviews the exact PR head; the owner decides merge.
- F-02 (RUSTSEC-2026-0344 / ruzstd) is remediated: the `zstd_rust` Bevy feature path is not enabled; only `zstd_c` is used for KTX2 Zstandard. The security gate must remain green.
