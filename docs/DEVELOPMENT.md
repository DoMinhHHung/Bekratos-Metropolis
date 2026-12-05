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

Desktop is the only platform verified for M00/M01 shell work. Windows, macOS,
Android, and iOS are not yet verified on physical devices.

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

## Application layout

- `src/main.rs` — thin entry point; only constructs and runs the app.
- `src/app/` — composition root (`build_app` / `build_app_with_config`).
- `src/config/` — central `DesktopConfig` (window / render / input / diagnostics).
- `src/input/` — desktop keyboard/mouse → `ActionState`; touch → `TouchState`.
- `src/diagnostics/` — optional FPS/frame-time and fixed-tick diagnostics.

Headless unit tests cover configuration defaults, composition, desktop input
mapping, touch lifecycle, and diagnostics wiring. They do not open a window or
require a GPU. Full `DefaultPlugins` desktop launch still needs a display.

## Touch input prototype (M01-D)

Architecture:

- Bevy emits `TouchInput` events (`Started` / `Moved` / `Ended` / `Canceled`).
- `map_touch_input` consumes those events into project-owned `TouchState`.
- Each contact is keyed by finger `id` and stores `position` and `window`.
- `TouchState` is **separate** from desktop `ActionState` so multi-touch edges
  are not collapsed into single-shot mouse-style actions.

Multi-touch behaviour:

- Contacts are independent. Ending or canceling one finger leaves others active.
- A canceled contact is removed from the active set (no stuck press).
- `touch_enabled` is captured at plugin construction; runtime config mutation
  does not reconfigure the plugin.

Unusual event sequences (documented production behaviour):

- Unknown `Ended` / `Canceled` / `Moved` (id never started): ignored; no
  spurious edges or active contacts.
- Duplicate `Started` for an already-active id: updates position/window and
  emits another `just_started` edge; active set still has one entry for that id.
- `Started` then `Ended` in the same frame (event order): both edges are
  recorded; contact is inactive at end of processing.

Contact identity limitation:

- Contacts are keyed by Bevy touch ID alone (same convention as Bevy `Touches`).
- Equal IDs from different windows are **not** distinguished. This is a known
  prototype limitation, not a claim of globally unique contact identity.

Limitations:

- Headless unit tests inject `TouchInput` events; they are **not** a substitute
  for Android/iOS device verification.
- No gesture recognition (pinch, pan, rotate).
- No claim of verified mobile packaging or store builds.

## Runtime diagnostics (M01-E)

Activation:

- `DiagnosticsConfig.enabled` defaults to `false`.
- When `true` at composition time, `RuntimeDiagnosticsPlugin` registers:
  - Bevy `FrameTimeDiagnosticsPlugin` (FPS, frame time, frame count)
  - Bevy `LogDiagnosticsPlugin` (periodic console output)
  - `FixedTickCounter` resource, incremented on `FixedUpdate` only
  - Custom diagnostic path `bekratos/fixed_tick_count` (cumulative; history length 0)

Rendered frames vs fixed ticks:

- Frame diagnostics measure the render/Update loop.
- `FixedTickCounter` measures how many fixed schedules ran; it does **not**
  imply city-simulation logic exists. Default fixed timestep is unchanged.
- Counter type is `u64` with wrapping overflow (not reachable in practical sessions).

When disabled, diagnostics plugins and the fixed-tick systems are not registered.

## Notes

- Application tests exist for:
  - configuration defaults and composition wiring;
  - desktop keyboard/mouse mapping (pressed / just-pressed / just-released,
    hold across frames, unbound inputs, disabled flags with control paths);
  - touch lifecycle and multi-touch independence (including cancel and idle
    edge clearing);
  - runtime diagnostics registration and fixed-tick counter behaviour.
- Do not claim gameplay or functional coverage beyond those tests.
- The security gate must remain green.
- Keep changes scoped to the active milestone. Read AGENTS.md and the relevant
  milestone specification before implementing.
- Grok reports evidence; Claude reviews the exact PR head; the owner decides merge.
- F-02 (RUSTSEC-2026-0344 / ruzstd) is remediated: the `zstd_rust` Bevy feature
  path is not enabled; only `zstd_c` is used for KTX2 Zstandard. The security
  gate must remain green.
- M01 roadmap checkboxes are updated only after verified merge and owner approval.
