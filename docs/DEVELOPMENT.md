# Development workflow

Run: cargo fmt --all -- --check; cargo clippy --locked --all-targets --all-features -- -D warnings; cargo test --locked; cargo check --locked.

Linux build prerequisites (Debian/Ubuntu): a C toolchain, pkg-config, libasound2-dev, libudev-dev and libwayland-dev.

1. Read AGENTS.md, milestone spec and relevant architecture/ADR docs.
2. Use a focused branch and one coherent task per PR.
3. Update tests/docs with code.
4. Run checks and target-specific validation; state unavailable checks honestly.
5. Grok reports evidence; Claude reviews exact PR head; owner decides merge.
6. Mark roadmap items complete only after verified merge.

## Low-resource development
Use cargo check for quick feedback; retain incremental target cache; avoid all-features locally unless needed. Revisit build profiles after measuring the developer machine. Do not adopt nightly compiler backends without an experiment.

Desktop is the initial dev target. Mobile readiness requires Android/iOS builds and device validation.
