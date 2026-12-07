# M02 World and Terrain — Architecture Design Proposal

**Status:** Discovery / design only. API-invariant correction pass (F-08a, F-10a/b/c). **Not approved for implementation.**
**Scope:** Coordinate model, terrain storage interface, camera architecture, selection, chunking analysis.
**Constraints:** No new dependencies without evidence; no Bevy upgrade; authoritative world data separate from rendering; simulation independent of render FPS; avoid premature abstraction; no gameplay/simulation/networking/persistence implementation.

Document history:
- Initial proposal → `69c0792…`
- Review fixes F-01…F-07 → `685182a…`
- Boundary / conversion / tolerance pass → `1b3e4dd…`
- Edge-case F-08…F-10 → `8feb300…`
- This revision: F-08a checked owner_axis subtraction; F-10a private GridConfig fields; F-10b InvalidGridConfig only; F-10c MAX_INTERVALS = 4096.

---

## 1. Current architecture audit

### Repository state (verified against source at design time)

| Area | Current state |
|------|---------------|
| Entry | `src/main.rs` thin; calls `app::build_app().run()` |
| Composition | `src/app/mod.rs`: `DefaultPlugins` + `WindowPlugin`, `DesktopInputPlugin`, optional `RuntimeDiagnosticsPlugin`, single `Camera3d::default()` on Startup |
| Config | `src/config/mod.rs`: `DesktopConfig` (window / empty RenderConfig / input / diagnostics) |
| Input | `src/input/mod.rs`: see §5.1 audit below |
| Diagnostics | Fixed-tick counter on `FixedUpdate` only; frame diagnostics optional |
| World / terrain / camera controls / selection / chunks | **Absent** |
| Dependencies | Bevy 0.19 (feature-selected to avoid `zstd_rust`); no extra crates |

### Relevant principles already recorded

- Authoritative city data separate from presentation.
- Simulation tick independent of render FPS.
- Data-oriented design guided by profiling.
- PC + mobile with platform-appropriate input.
- Significant decisions go into ADRs.

### Bevy 0.19.1 facts used (verified)

- Coordinate system: right-handed, **Y-up**, camera “forward” = **−Z**.
- `Transform` / `GlobalTransform` use `f32` (`Vec3`).
- `Camera::viewport_to_world(&self, camera_transform: &GlobalTransform, viewport_position: Vec2) -> Result<Ray3d, ViewportConversionError>` (Bevy 0.19; `Ray3d` has `origin: Vec3`, `direction: Dir3`).
- Default fixed timestep unchanged; project already separates fixed ticks from frames.

No floating-origin plugin is present. Adding one remains a later dependency decision.

---

SEE_FULL_FILE_IN_ARTIFACTS_DUE_TO_SIZE_LIMITS
