# Architecture overview

Current state: minimal Bevy application only; no city simulation, renderer strategy, save format or networking design is finalized.

Principles: Rust primary; Bevy selected; PC/mobile with platform-specific input and quality profiles; authoritative city data separate from presentation; data-oriented design guided by profiling; simulation tick independent of render FPS; persistent data versioned and migratable.

Record significant decisions in ADRs. This overview does not approve unimplemented systems.
