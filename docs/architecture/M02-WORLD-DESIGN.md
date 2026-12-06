# M02 World and Terrain — Architecture Design Proposal

**Status:** Discovery / design only. Final correction pass after independent review. **Not approved for implementation.**
**Scope:** Coordinate model, terrain storage interface, camera architecture, selection, chunking analysis.
**Constraints:** No new dependencies without evidence; no Bevy upgrade; authoritative world data separate from rendering; simulation independent of render FPS; avoid premature abstraction; no gameplay/simulation/networking/persistence implementation.

Document history:
- Initial proposal → `69c0792…`
- Review fixes F-01…F-07 → `685182a…`
- This revision: remaining blocking corrections (Bevy boundary, conversion invariants, sample ownership, concrete tolerances, chunk/spacing ratio).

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

## 2. World coordinate model

### 2.1 Axes and handedness

**Recommendation:** Align authoritative world axes with Bevy presentation space for M02:

- **+X** right
- **+Y** up
- **+Z** depth (camera looks toward −Z)

**Alternatives**

| Option | Pros | Cons |
|--------|------|------|
| A. Match Bevy (Y-up, RH, forward −Z) | No axis conversion for meshes/cameras | Less familiar to some city-builder / GIS mental models |
| B. Map-plane XY, height Z (Z-up) | Familiar for 2.5D / GIS | Continuous conversion; higher bug risk |

**Recommended:** Option A. Revisit Z-up only if tooling forces it (owner decision).

### 2.2 World unit

**Recommendation (owner decision):** 1 world unit = **1 metre**.

Rationale: Cities: Skylines scale (cell ≈ 8 m; tile ≈ 1.92 km; full map ≈ 17.28 km). A 10–20 km playable extent is a realistic large-city target. Zoning cell size is independent (see §6.1) and out of M02 if not needed.

### 2.3 Numeric representation

| Layer | Representation | Notes |
|-------|----------------|-------|
| Authoritative positions | `f64` components in `WorldPos` | City scale; headroom for geometry |
| Terrain sample storage | `f32` heights (metres) | Memory; see §4.5 |
| Presentation | Bevy `f32` `Transform` / `GlobalTransform` | Engine constraint; **adapter only** |

**Alternatives:** pure `f32`; fixed-point; floating origin (`big_space` et al.).

**Recommended for M02:** `f64` authoritative positions, `f32` sample storage and Bevy transforms. No floating origin and no new crates in M02.

### 2.4 Coordinate origins

Four distinct concepts — do not collapse them:

| Origin | Meaning | Who owns it |
|--------|---------|-------------|
| **Global world origin** | The single fixed (0,0,0) of authoritative `WorldPos`. Never moves during a session. | World types |
| **Map-local origin** | Offset of a loaded map’s data relative to global world origin (map file stores samples in local space; loader applies `map_origin: WorldPos`). | Map load path (future); M02 test maps may use identity |
| **Terrain elevation datum** | Vertical reference for height samples (usually Y = 0 at “sea level” or mean ground). Independent of horizontal origin. | Height data |
| **Chunk coordinate origin** | Chunk (0,0) covers the global world region whose min corner is at global (0,0) in XZ for the chosen chunk extent; Euclidean division rules apply. | Chunk helpers |

**Map creation / loading implications**

- A map asset may be authored in map-local coordinates.
- Loading composes global position via a **checked** API: `global = try_compose(map_local, map_origin)` (§2.5). Map-local never silently redefines global meaning.
- Multiple maps (if ever) each have their own `map_origin`; global space remains one continuum.
- M02 test maps must document whether they use identity `map_origin` or a non-zero offset.

**Playable bounds** are soft limits in global space (e.g. half-extent), enforced by systems, not by the coordinate type.

### 2.5 Safe coordinate APIs (authoritative `world` module — **no Bevy types**)

Do **not** silently saturate, wrap, or NaN-propagate. Checked constructors only; invalid values never become a live `WorldPos`.

Illustrative API (not implemented). **This module must not import or name Bevy types.**

```rust
/// Authoritative world position (metres, Y-up). Components are always finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPos {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldCoordError {
    NonFinite,
    InvalidSize,              // size <= 0 or non-finite
    IntegerOverflow,          // floor result outside i32 range
    Float32Overflow,          // magnitude not representable as finite f32
    CompositionOverflow,      // finite + finite produced non-finite (map compose)
    OutOfTerrainBounds,       // height query policy (see §4.4)
    IncompatibleGridSpacing,  // chunk_extent / sample_spacing not positive integer (§6.1)
}

impl WorldPos {
    /// Error if any component is NaN or ±infinity.
    pub fn try_new(x: f64, y: f64, z: f64) -> Result<Self, WorldCoordError>;

    pub fn x(self) -> f64;
    pub fn y(self) -> f64;
    pub fn z(self) -> f64;

    /// Euclidean floor into cells. `cell_size_m` must be finite and > 0.
    pub fn to_cell(self, cell_size_m: f64) -> Result<CellCoord, WorldCoordError>;

    pub fn from_cell_center(cell: CellCoord, cell_size_m: f64) -> Result<Self, WorldCoordError>;

    /// Checked translation: `self + delta`, component-wise.
    /// Finite operands can still overflow to ±infinity; that is `CompositionOverflow`.
    pub fn try_translate(self, dx: f64, dy: f64, dz: f64) -> Result<Self, WorldCoordError>;
}

/// Compose map-local position with map origin into global world space.
/// Equivalent to `map_origin.try_translate(local.x(), local.y(), local.z())`
/// but named for load paths. Returns `CompositionOverflow` or `NonFinite` as appropriate.
pub fn try_compose_map_local(
    map_local: WorldPos,
    map_origin: WorldPos,
) -> Result<WorldPos, WorldCoordError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellCoord { pub x: i32, pub z: i32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord { pub x: i32, pub z: i32 }

impl ChunkCoord {
    pub fn from_world(pos: WorldPos, chunk_extent_m: f64) -> Result<Self, WorldCoordError>;
    pub fn neighbors(self) -> [ChunkCoord; 8];
}
```

**Presentation adapter (lives outside `world`, e.g. `world_bevy` or `camera` integration)**

```rust
// Illustrative — NOT part of authoritative world API.
// Module may depend on `world` + Bevy.

use bevy::math::Vec3;
use world::{WorldPos, WorldCoordError};

/// Lossy f64 → f32. Errors if any WorldPos component is non-finite
/// (should be impossible if WorldPos invariant holds) or magnitude
/// exceeds finite f32 range (~±3.4028235e38). Rounding/subnormals are OK.
pub fn world_pos_to_vec3(p: WorldPos) -> Result<Vec3, WorldCoordError>;

/// Bevy → world. Rejects NaN/infinity on any Vec3 component (`NonFinite`).
/// Finite values always produce a valid WorldPos (f32→f64 promotion).
pub fn try_world_pos_from_vec3(v: Vec3) -> Result<WorldPos, WorldCoordError>;
```

**Lossy conversions (explicit)**

| Conversion | Where | Loss | Handling |
|------------|-------|------|----------|
| `WorldPos` → Bevy `Vec3` | presentation adapter | Rounding; possible magnitude overflow | Checked; `Float32Overflow` |
| Bevy `Vec3` → `WorldPos` | presentation adapter | None beyond f32’s existing quantization | `NonFinite` rejected; else OK |
| World → cell / chunk | `world` | Quantization | Euclidean floor; size validated |
| Map-local + origin → global | `world` | Possible overflow of sum | `CompositionOverflow` |
| Height `f32` sample → `f64` | `world` height | Promotion only | Always safe |
| Bilinear in `f64` | `world` height | FP rounding | Tolerance tests only (§7) |

**Negative floor semantics:** Grid conversions use Euclidean division so indices step uniformly across zero.

**Integer overflow:** Floor to `i32` outside `i32::MIN..=i32::MAX` → `IntegerOverflow`. Do not wrap.

**Composition:** `try_compose_map_local` / `try_translate` must not construct a `WorldPos` with non-finite components. Finite + finite can overflow; that is an explicit error, not saturation.

### 2.6 Authoritative vs presentation

| Concern | Authoritative (`world`) | Presentation / adapter |
|---------|-------------------------|------------------------|
| Types | `WorldPos`, `CellCoord`, `ChunkCoord`, height samples | `Transform`, meshes, camera, input, `Vec3` bridges |
| Schedule | Prefer fixed / sim schedules | Update / render |
| Bevy dependency | **None** | Bevy + `world` |
| Identifiers | Domain keys only (`ChunkCoord`, optional `ChunkId`); **no `Entity`** | Bevy `Entity` |
| Conversion methods | **None that name Bevy types** | `world_pos_to_vec3` / `try_world_pos_from_vec3` |

### 2.7 Large-world / floating origin

**M02:** Not required. Revisit only after measured `f32` presentation error or a product decision for much larger extents. Any dependency needs an ADR and owner approval.

---

## 3. Domain / Bevy boundary

### Rules

- The `world` module must not depend on Bevy ECS, rendering, input, or `bevy::math`.
- Authoritative APIs must not take or return `Entity` or any Bevy type.
- Bevy conversions exist only in a presentation/integration adapter that depends on both Bevy and `world`.
- Do not introduce a generic `SpatialQuery` trait that returns `Entity` in M02.
- Selection and camera live outside `world`.

### Identifiers

Prefer `ChunkCoord` as the natural key. Optional domain ID if needed:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkId(pub u64);
```

No speculative entity-like registries in M02.

### Selection result (presentation layer)

```rust
/// Presentation-side pick result. Lives outside `world`.
pub struct WorldPick {
    pub world: WorldPos,
    pub cell: Option<CellCoord>,
    pub hit_terrain: bool,
}

// screen_to_ground: Bevy Camera + GlobalTransform + HeightGrid
// → Option<WorldPick> / Result<..., PickError>.
// Uses adapter for Vec3 ↔ WorldPos. No Entity in this API for M02.
```

---

## 4. Terrain data

### 4.1 Goals

- Height sampling with defined, testable behaviour.
- Independent of rendered meshes (meshes are derived views).
- Clear ownership of samples vs cells; consistent neighbours; no position seams from policy alone.

### 4.2 Alternatives

| Option | Storage | Pros | Cons |
|--------|---------|------|------|
| A. Chunked uniform grid | Dense per chunk | Simple, cache-friendly | Memory scales with area × resolution |
| B. Sparse map | Hash-backed | Memory for sparse maps | Neighbour complexity |
| C. Procedural only | Seed | Tiny memory | Editability; cross-platform FP |

**Recommended for M02 prototype:** Option A.

### 4.3 Sample ownership and boundary samples

**Terminology**

- **Cell:** half-open interval in XZ of size `terrain_sample_spacing_m`.
- **Sample:** height at a grid point (cell corner).
- **Boundary (shared) samples:** the samples that lie on a chunk’s min/max faces, including corners. They belong to the chunk’s **closed** sample grid (`N` intervals ⇒ `N + 1` samples per axis). They are **not** “ghost” samples.
- **Ghost samples** (optional, **not required in M02**): samples stored strictly outside a chunk’s owned closed grid for neighbour-independent filtering. If introduced later, they are a separate concept from boundary samples.

**Canonical ownership of a global sample coordinate**

Every global sample lattice point `(sx, sz)` in integer sample indices (metres / spacing, Euclidean) has exactly one canonical owner chunk:

1. Let `extent_samples = chunk_extent_m / terrain_sample_spacing_m` (positive integer by config validation, §6.1).
2. Owner chunk X = `sx.div_euclid(extent_samples)` when `sx` is not on a positive boundary of a chunk; for a sample that lies on the **maximum** face of a chunk (i.e. `sx` is divisible by `extent_samples` and `sx != 0` in the sense of a shared max edge), the canonical owner is the chunk with the **smaller** chunk index along that axis (the chunk for which this sample is the max-edge sample).
3. Equivalent practical rule: **canonical owner = floor_div of the sample index toward −∞ using extent, then if the sample lies on the shared max edge, the lower-index chunk owns it.** Corners shared by four chunks are owned by the chunk with the minimum `(chunk_x, chunk_z)` in lexicographic order (min x, then min z).

This single rule covers edges and corners without ambiguity.

**Duplication for local sampling/meshing**

- Each chunk **stores** a full closed grid including its max-edge boundary samples so bilinear sampling and mesh generation need no neighbour read at runtime.
- Duplicated boundary values on the higher-index neighbour must **equal** the canonical owner’s values.
- **M02 (static grids):** consistency is an **initialization rule** — when building or loading chunk data, copy canonical boundary values into neighbour storage. No runtime editor, so no atomic multi-chunk transaction is required in M02.
- **Future editing:** any write to a boundary sample must update the canonical owner and all duplicated copies in one logical transaction; that is out of scope for M02 implementation.

**Sampling at exact boundaries:** height APIs use the closed sample grid; a query on a boundary returns the shared sample value (canonical data). No left/right ambiguity for the scalar height.

**Mesh seams:** identical boundary sample values + matching triangulation along the shared edge ⇒ vertex positions match. Normal continuity is optional later; M02 may accept normal discontinuities if positions match.

### 4.4 Outside-bounds behaviour

| API | Outside terrain horizontal bounds |
|-----|-----------------------------------|
| `height_at_checked` | `Err(WorldCoordError::OutOfTerrainBounds)` |
| `height_at_clamped` | Clamp XZ to valid sample rectangle, then sample |

No single ambiguous `height_at`. Call sites choose. Tests cover both.

Vertical datum: sample Y is absolute metres relative to the terrain elevation datum. Extreme Y is a valid result, not a domain error.

### 4.5 Storage `f32` vs sampling `f64`

- Store heights as `f32` metres.
- Promote to `f64` for interpolation and API return values.
- Bilinear (or equivalent) is defined in `f64`. No bitwise cross-platform claim (§7).

```rust
pub struct TerrainBounds { /* min/max XZ global metres */ }

pub struct HeightGrid { /* chunked/flat; spacing; bounds; f32 samples */ }

impl HeightGrid {
    pub fn height_at_checked(&self, x: f64, z: f64) -> Result<f64, WorldCoordError>;
    pub fn height_at_clamped(&self, x: f64, z: f64) -> f64;
    pub fn bounds(&self) -> TerrainBounds;
}
```

Prefer concrete types in M02 over trait objects unless a second backend appears.

---

## 5. Input and camera integration

### 5.1 Audit of actual M01 `src/input/mod.rs`

What exists today:

- `DesktopAction`: `RequestExit`, `PrimaryPointer`, `SecondaryPointer` only.
- `ActionState`: `just_pressed` / `pressed` / `just_released` for those actions.
- Mapping from `ButtonInput<KeyCode>` and `ButtonInput<MouseButton>` only.
- `TouchState`: contacts by Bevy touch id; positions; start/end/cancel edges.
- **No** keyboard axes, **no** mouse motion/cursor delta, **no** wheel, **no** gesture recognizer.

M02-C cannot assume continuous camera input already exists on `ActionState`.

### 5.2 Missing input contracts for M02-C (document only)

**Desktop continuous input:** key axes; pointer position; pointer delta while held; wheel delta.

**Multi-touch gestures:** separate layer reading `TouchState` → pan / pinch / rotate deltas. Must not replace `TouchState`.

**Camera controller input (illustrative, presentation-only):**

```rust
pub struct CameraControlInput {
    pub pan_xz: (f32, f32),        // units decided at M02-C with tests
    pub orbit_yaw_pitch: (f32, f32),
    pub zoom_delta: f32,
}
```

### 5.3 Camera architecture

- Single `Camera3d`; presentation state e.g. `WorldCameraController { focus: WorldPos, distance, yaw, pitch }`.
- Reads control input; writes Bevy `Transform` via adapter (`world_pos_to_vec3`).
- Does not mutate authoritative simulation state.
- Desktop first is acceptable; mobile gestures follow.

---

## 6. Chunking, scale parameters, and benchmarks

### 6.1 Scale parameters and compatibility

| Parameter | Meaning | M02 |
|-----------|---------|-----|
| `chunk_extent_m` | Chunk side length in XZ (metres) | Required |
| `terrain_sample_spacing_m` | Distance between adjacent height samples | Required |
| `zoning_cell_size_m` | Gameplay/zoning grid | **Out of M02** unless explicitly added later |

**M02 compatibility rule**

- `chunk_extent_m / terrain_sample_spacing_m` must be a **positive integer** (number of sample intervals per chunk axis).
- Validate at configuration construction; on failure return `WorldCoordError::IncompatibleGridSpacing` (or a dedicated config error that maps to it).
- **Validation method (avoid unsafe approximate equality):** require both values to be finite and `> 0`. Compute `ratio = chunk_extent_m / terrain_sample_spacing_m`. Accept only if `ratio` is finite, `ratio >= 1.0`, and `ratio == (ratio as u32) as f64` **or** equivalently `chunk_extent_m == terrain_sample_spacing_m * k` for integer `k >= 1` checked with an exact multiply in `f64` and bit-equality / documented epsilon **only if** the product is constructed from integer `k` chosen by the caller. Preferred API: construct from `(sample_spacing_m, intervals_per_chunk: u32)` and derive `chunk_extent_m = spacing * intervals as f64`, so the ratio is integral by construction.

### 6.2 Memory examples (illustrative assumptions stated)

Assume sample spacing = **1 m**, closed grid **N intervals ⇒ N+1 samples**, height `f32`:

| Chunk extent | Intervals/axis | Samples/axis | Samples/chunk | Height memory/chunk |
|--------------|----------------|--------------|---------------|---------------------|
| 64 m | 64 | 65 | 4 225 | ≈ 16.5 KiB |
| 128 m | 128 | 129 | 16 641 | ≈ 65 KiB |
| 256 m | 256 | 257 | 66 049 | ≈ 258 KiB |
| 512 m | 512 | 513 | 263 169 | ≈ 1.00 MiB |

Always state spacing and edge convention when quoting memory. These are planning figures, not measured results.

### 6.3 Chunk coordinates

- Euclidean division by `chunk_extent_m`.
- Half-open world coverage in XZ; closed sample storage including max edge (duplicated per §4.3).
- Negative indices supported and tested.

### 6.4 Streaming lifecycle (prototype)

Unloaded → Loading → Ready → Unloading. Desired set from camera focus; per-frame budget. In-memory test maps suffice for M02.

### 6.5 Benchmark matrix (no pre-selected “winner”)

| chunk_extent_m | sample_spacing_m | Map extent | Metrics to **record** (not invent) |
|----------------|------------------|------------|-------------------------------------|
| 64 | 1 | ≥ 2 km × 2 km | load/unload µs; resident chunks; sample throughput; frame time static + pan across ≥ 4 boundaries |
| 128 | 1 | same | same |
| 256 | 1 | same | same |
| 128 | 2 | same | spacing sensitivity |

Pass criterion: matrix executed and numbers written in notes. No FPS claim beyond data.

---

## 7. Determinism and numerical tolerances

| Claim | M02 stance |
|-------|------------|
| Data/query determinism with tolerances | Same grid + same inputs ⇒ results within documented bounds on a given platform |
| Bitwise cross-platform determinism | **Not claimed** for `f64` interpolation |

### Concrete M02 test tolerances

**1. Grid-point samples**

- Read at exact sample lattice points after `f32`→`f64` promotion: **exact equality** with the stored value promoted to `f64`.

**2. Bilinear interpolation**

- Algorithm: standard bilinear in `f64` on the four surrounding sample values.
- **Tolerance:** absolute error ≤ **1×10⁻³ m** versus a reference computed in the test harness with the same four `f64` corners and the same weights.
- **Reference inputs (minimum set):**  
  - Cell centre (weights 0.5, 0.5).  
  - Point at (0.25, 0.75) within a cell.  
  - Point exactly on a cell edge but not a corner.  
  - Point on a chunk boundary sample (shared edge).
- Rationale: 1 mm is tighter than typical city-builder placement needs and comfortable versus `f32` height storage noise at terrain scales; it does not pretend ULP-level identity across platforms.

**3. `f64` → `f32` → `f64` round-trip (presentation adapter)**

Using `world_pos_to_vec3` then `try_world_pos_from_vec3` on pure horizontal offsets (y = 0):

| |x|, |z| magnitude | Max absolute error per axis (metres) |
|---------------------|--------------------------------------|
| 0 | 0 (exact) |
| 1 km (1×10³) | ≤ 2⁻¹³ ≈ **1.2×10⁻⁴** (f32 ULP order at 2¹⁰) |
| 10 km (1×10⁴) | ≤ 2⁻¹⁰ ≈ **1×10⁻³** |

Assert measured error ≤ these limits in tests. Values above are realistic upper bounds for IEEE-754 `f32` at those magnitudes; implementation may be tighter.

**4. Composition**

- `try_compose_map_local` with finite inputs that overflow → `CompositionOverflow`, never a non-finite `WorldPos`.

---

## 8. Module boundaries and dependency direction

```
src/
  world/              # NO Bevy dependency, NO bevy::math
    mod.rs            # WorldPos, CellCoord, ChunkCoord, errors, compose
    height.rs         # HeightGrid, sampling
    chunk.rs          # ChunkCoord helpers, optional store
  world_bevy/         # OR camera/selection integration module
    mod.rs            # world_pos_to_vec3, try_world_pos_from_vec3 only
  camera/             # Bevy + world + input contracts
  selection/          # Bevy + world (picks; adapter for Vec3)
  input/              # existing M01; extended later
  app/                # composition root
```

- `world` → std / pure math only.
- Adapter and presentation depend on `world` + Bevy.
- Future simulation depends on `world` only.

---

## 9. Test strategy

| Area | Coverage |
|------|----------|
| Coordinates | `try_new` rejects non-finite; size validation; Euclidean floor ±/0; integer overflow; composition overflow |
| Adapter | `Float32Overflow`; non-finite Vec3 rejected; round-trip envelopes at 0 / 1 km / 10 km |
| Origins | `try_compose_map_local` for identity and non-zero origin |
| Height | Grid-point exactness; bilinear ≤ 1×10⁻³ m vs reference; checked vs clamped; boundary sample equality across neighbour storage |
| Config | Reject non-integral `chunk_extent / spacing`; prefer construct-from-intervals API |
| Chunks | Neighbours; negative indices; desired set around focus |
| Camera / selection | No mutation of authoritative world resources; pick returns `WorldPos` without `Entity` |

Headless unit tests for pure `world` logic.

---

## 10. Performance benchmark plan

See §6.5. Record only measured numbers. No invented results.

---

## 11. Risks, owner decisions, unresolved items

### Decisions requiring owner approval

1. World unit = 1 metre (or alternate).
2. Global origin convention for first maps (centre vs corner of playable AABB).
3. Confirm `f64` positions + `f32` samples for M02.
4. Playable half-extent target.
5. Whether an ADR is mandatory before M02-A (recommended).
6. Outside-bounds default for later gameplay (both APIs remain).
7. Strict cross-platform bitwise determinism in M02? (default **no**).
8. Z-up only if tooling demands it.

### Risks

- Bevy types leaking back into `world` via convenience methods.
- Map-local silently treated as global.
- Boundary sample drift between neighbours after future edits (M02 static only).
- Camera work blocked on missing continuous input contracts.

### Unresolved technical uncertainty

- Mesh normal policy beyond matching edge positions.
- Whether height **editing** appears in any M02 slice (default: static/test grids only).
- Final units for `CameraControlInput` deltas (decide at M02-C).

---

## 12. Implementation breakdown (M02-A … M02-E)

Only after **another** independent review and **explicit owner approval** of this document.

| Slice | Content | Acceptance criteria | Dependencies |
|-------|---------|---------------------|--------------|
| **M02-A** | `world` types + errors + checked compose/translate + cell/chunk math; **zero Bevy imports in `world`**; unit tests (non-finite, negatives, overflow, composition) | Tests green; grep/architecture check: no Bevy in `world` | Owner approval of this doc |
| **M02-B** | `HeightGrid`; boundary sample init rule; checked/clamped sampling; bilinear tolerance tests; config rejects non-integral extent/spacing | Independent of meshes; tolerances §7 | M02-A |
| **M02-C** | Continuous input contracts + desktop camera; adapter for `WorldPos`↔`Vec3`; optional gesture layer on `TouchState` | Explorable scene; camera does not mutate authoritative world | M02-A, input extensions, adapter |
| **M02-D** | Screen→ground pick via `Camera::viewport_to_world` + height; `WorldPick` without domain `Entity` | Pick tests | M02-A/B, camera, adapter |
| **M02-E** | Chunk lifecycle prototype; **benchmark matrix** §6.5 recorded | Numbers in notes; negative chunks; validated spacing ratio | M02-A/B |

**Do not open an implementation PR for M02-A until this revised proposal passes independent review and owner approval.**

---

## 13. ADR recommendation

Before M02-A code lands, propose ADR:

- **Title:** World coordinate system, unit, precision, and origins for M02+
- **Context:** Bevy Y-up RH; city-scale metres; sim vs presentation; map-local vs global; Bevy-free `world` module.
- **Decision:** Y-up aligned with Bevy; 1 m unit; `f64` positions / `f32` samples / `f32` presentation via adapter; explicit `map_origin` compose; integral chunk/spacing ratio; tolerance-based determinism only; no floating origin in M02.
- **Consequences:** Checked APIs; adapter owns Bevy conversions; revisit floating origin or fixed-point only with evidence.

Format per `docs/adr/README.md`.

---

## Corrections map (this revision)

| Finding | Section(s) updated |
|---------|---------------------|
| **F-01** Bevy types on `WorldPos` | §2.5 (Bevy methods removed from domain); §2.6; §3; §8; §12 M02-A |
| **F-02** Conversion / composition invariants | §2.5 (`try_translate`, `try_compose_map_local`, `CompositionOverflow`); adapter non-finite rules |
| **F-04** Boundary vs ghost; canonical ownership | §4.3 (renamed boundary samples; lex-min corner rule; static init vs future edit) |
| **F-06** Concrete tolerances | §7 (1×10⁻³ m bilinear; round-trip table at 0 / 1 km / 10 km) |
| **F-07** Chunk/spacing ratio | §6.1 (positive integer ratio; construct-from-intervals preferred); §9; §12 M02-B/E |

**Next step:** Independent re-review and explicit owner approval. No M02-A implementation until then.
