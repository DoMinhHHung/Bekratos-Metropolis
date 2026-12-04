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

## Application layout (M01-A–C)

- `src/main.rs` — thin entry point; only constructs and runs the app.
- `src/app/` — composition root (`build_app` / `build_app_with_config`).
- `src/config/` — central `DesktopConfig` (window / render / input / diagnostics defaults).
- `src/input/` — desktop mouse/keyboard → logical `DesktopAction` mapping and `ActionState`.

Headless unit tests cover configuration defaults and input mapping semantics.
They do not open a window or require a GPU. Full `DefaultPlugins` desktop launch still needs a display.

## Notes

- Application tests exist for config defaults and desktop input mapping (pressed / just-pressed / just-released).
- Do not claim gameplay or functional coverage beyond those tests.
- Keep changes scoped to the active milestone. Read AGENTS.md and the relevant milestone specification before implementing.
- Grok reports evidence; Claude reviews the exact PR head; the owner decides merge.
- F-02 (RUSTSEC-2026-0344 / ruzstd) is remediated: the `zstd_rust` Bevy feature path is not enabled; only `zstd_c` is used for KTX2 Zstandard. The security gate must remain green.
- M01 roadmap checkboxes are not marked complete after A–C; remaining M01 work (diagnostics, mobile path, feature notes) is still open.
