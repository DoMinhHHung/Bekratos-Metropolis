# M02 World and Terrain — Architecture Design Proposal

**Status:** Discovery / design only. Revised after independent review (F-01…F-07). Not approved for implementation.
**Scope:** Coordinate model, terrain storage interface, camera architecture, selection, chunking analysis.
**Constraints:** No new dependencies without evidence; no Bevy upgrade; authoritative world data separate from rendering; simulation independent of render FPS; avoid premature abstraction; no gameplay/simulation/networking/persistence implementation.

Document history:
- Initial proposal at `facd162…` → commit `69c0792…`
- This revision addresses review findings F-01 through F-07.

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
- `Camera::viewport_to_world(&self, camera_transform: &GlobalTransform, viewport_position: Vec2) -> Result<Ray3d, ViewportConversionError>` (Bevy 0.19 API; returns `Ray3d` with `origin: Vec3` and `direction: Dir3`).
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

Rationale: Cities: Skylines scale (cell ≈ 8 m; tile ≈ 1.92 km; full map ≈ 17.28 km). A 10–20 km playable extent is a realistic large-city target. Zoning cell size is independent (see §6.1).

### 2.3 Numeric representation

| Layer | Representation | Notes |
|-------|----------------|-------|
| Authoritative positions | `f64` components in `WorldPos` | City scale; headroom for geometry |
| Terrain sample storage | `f32` heights (metres) | Memory; see §4.5 |
| Presentation | Bevy `f32` `Transform` / `GlobalTransform` | Engine constraint |

**Alternatives:** pure `f32`; fixed-point; floating origin (`big_space` et al.).

**Recommended for M02:** `f64` authoritative positions, `f32` sample storage and Bevy transforms. No floating origin and no new crates in M02.

### 2.4 Coordinate origins (F-03)

Four distinct concepts — do not collapse them:

| Origin | Meaning | Who owns it |
|--------|---------|-------------|
| **Global world origin** | The single fixed (0,0,0) of authoritative `WorldPos`. Never moves during a session. | World types |
| **Map-local origin** | Offset of a loaded map’s data relative to global world origin (e.g. map file stores samples in local space; loader applies `map_origin: WorldPos`). | Map load path (future); M02 test maps may use identity |
| **Terrain elevation datum** | Vertical reference for height samples (usually Y = 0 at “sea level” or mean ground). Independent of horizontal origin. | Height data |
| **Chunk coordinate origin** | Chunk (0,0) covers the global world region whose min corner is at global (0,0) in XZ when using the chosen chunk extent; see Euclidean division rules. | Chunk helpers |

**Map creation / loading implications**

- A map asset may be authored in map-local coordinates.
- Loading applies an explicit `map_origin` (global `WorldPos`) so map-local never silently redefines global meaning.
- Multiple maps (if ever) each have their own `map_origin`; global space remains one continuum.
- M02 test maps should document whether they use identity `map_origin` or a non-zero offset.

**Playable bounds** are soft limits in global space (e.g. half-extent), enforced by systems, not by the coordinate type.

### 2.5 Safe coordinate APIs (F-02)

Do **not** silently saturate, wrap, or NaN-propagate. Prefer checked constructors and conversion functions that return explicit errors.

Illustrative error type and API (not implemented):

```rust
/// Authoritative world position (metres, Y-up). Components must be finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPos {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldCoordError {
    NonFinite,
    InvalidSize,           // cell/chunk size <= 0 or non-finite
    IntegerOverflow,       // f64 -> i32 (or i64) out of range
    Float32Overflow,       // f64 magnitude not representable in finite f32
    OutOfTerrainBounds,    // explicit policy for height queries (see §4.4)
}

impl WorldPos {
    /// Returns error if any component is NaN or infinite.
    pub fn try_new(x: f64, y: f64, z: f64) -> Result<Self, WorldCoordError>;

    pub fn x(self) -> f64;
    pub fn y(self) -> f64;
    pub fn z(self) -> f64;

    /// Floor division into discrete cells. `cell_size_m` must be finite and > 0.
    /// Uses Euclidean floor so negatives are consistent:
    ///   cell = floor(world / size)  via div_euclid semantics.
    pub fn to_cell(self, cell_size_m: f64) -> Result<CellCoord, WorldCoordError>;

    pub fn from_cell_center(cell: CellCoord, cell_size_m: f64) -> Result<Self, WorldCoordError>;

    /// Lossy: f64 -> f32. Errors if any component is non-finite or exceeds
    /// finite f32 range (approx ±3.4e38). Subnormal / rounding loss is allowed
    /// and is not an error; callers that need bounds should check magnitude first.
    pub fn try_to_bevy_vec3(self) -> Result<bevy::math::Vec3, WorldCoordError>;

    /// From presentation space. Always succeeds for finite Vec3; result is finite.
    pub fn from_bevy_vec3(v: bevy::math::Vec3) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellCoord { pub x: i32, pub z: i32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord { pub x: i32, pub z: i32 }

impl ChunkCoord {
    pub fn from_world(pos: WorldPos, chunk_extent_m: f64) -> Result<Self, WorldCoordError>;
    pub fn neighbors(self) -> [ChunkCoord; 8];
}
```

**Lossy conversions (explicit)**

| Conversion | Loss | Handling |
|------------|------|----------|
| `f64` → `f32` (`try_to_bevy_vec3`) | Rounding; possible overflow to non-finite | Checked; error on non-finite or out-of-range |
| World → cell / chunk | Quantization to grid | Documented Euclidean floor; size validated |
| Cell centre → world | Exact for the chosen size (within f64) | Size validated |
| Height sample `f32` → sample `f64` | Promotion; no new information | Always safe |
| Bilinear interpolation in `f64` | Floating-point rounding | Tolerance-based equality only (§7) |

**Negative floor semantics:** All grid conversions use Euclidean division (`div_euclid` / equivalent) so that cell/chunk indices step uniformly across zero.

**Integer overflow:** Converting a world coordinate to `i32` cell/chunk index must fail with `IntegerOverflow` when the mathematical floor is outside `i32::MIN..=i32::MAX`. Do not wrap.

### 2.6 Authoritative vs presentation

| Concern | Authoritative (`world`) | Presentation |
|---------|-------------------------|--------------|
| Types | `WorldPos`, `CellCoord`, `ChunkCoord`, height samples | `Transform`, meshes, camera, input |
| Schedule | Prefer fixed / sim schedules | Update / render |
| Bevy dependency | **None** in the `world` module | Bevy + `world` |
| Identifiers | Domain IDs only if needed (see §5); **no `Entity`**) | Bevy `Entity` |

### 2.7 Large-world / floating origin

**M02:** Not required. Revisit only after measured `f32` presentation error or a product decision for much larger extents. Any dependency needs an ADR and owner approval.

---

## 3. Domain / Bevy boundary (F-01)

### Rules

- The `world` module (coordinates, height data, chunk indices) must not depend on Bevy ECS, rendering, or input.
- Authoritative APIs must not take or return `bevy::prelude::Entity`.
- Do not introduce a generic `SpatialQuery` trait that returns `Entity` or other Bevy types in M02.
- Selection and camera live outside `world` and may use Bevy types at the presentation boundary only.

### Identifiers

If M02 needs a stable handle for a picked point or a loaded chunk slot, use a **domain-owned** ID, e.g.:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkId(pub u64); // or simply ChunkCoord as the key
```

Prefer `ChunkCoord` as the natural key for chunk data. Do not invent speculative entity-like registries in M02.

### Selection result (presentation layer)

```rust
/// Presentation-side pick result. Lives outside `world`.
pub struct WorldPick {
    pub world: WorldPos,
    pub cell: Option<CellCoord>,
    pub hit_terrain: bool,
}

// screen_to_ground uses Bevy Camera + GlobalTransform + HeightSampler
// and returns Option<WorldPick> or Result<..., PickError>.
// No Entity in this API for M02.
```

Spatial queries against roads/buildings are **out of scope** for M02; do not stub generic query traits that imply ECS integration.

---

## 4. Terrain data

### 4.1 Goals

- Height sampling with defined, testable behaviour.
- Independent of rendered meshes (meshes are derived views).
- Clear ownership of samples vs cells; consistent neighbours; no mesh seams from policy alone.

### 4.2 Alternatives

| Option | Storage | Pros | Cons |
|--------|---------|------|------|
| A. Chunked uniform grid | Dense per chunk | Simple, cache-friendly | Memory scales with area × resolution |
| B. Sparse map | Hash-backed | Memory for sparse maps | Neighbour complexity |
| C. Procedural only | Seed | Tiny memory | Editability; cross-platform FP |

**Recommended for M02 prototype:** Option A.

### 4.3 Sample ownership vs cell ownership (F-04)

- A **cell** is a half-open interval in XZ of size `terrain_sample_spacing_m` (see §6.1).
- A **sample** is a height value at a grid point (corner of cells).
- Each chunk of horizontal extent `chunk_extent_m` owns an interior set of cells `[min, max)` in chunk space.
- **Shared edge samples:** Adjacent chunks both need the height on the shared boundary so each can interpolate and build a mesh without reading the neighbour at runtime.

**Recommended policy (explicit, testable):**

1. Store samples on a **closed** grid per chunk: for `N` intervals along an axis, store `N + 1` samples (include both min and max edges).
2. On the shared boundary between chunk A (lower index) and chunk B, **both** store the same height values (duplicated edge samples). Writer authority: the chunk with the lexicographically smaller `ChunkCoord` (or a documented rule) is the source of truth when generating or editing; the neighbour copies the edge.
3. **Ghost/border samples:** The `+1` edge samples are exactly the ghost row/column needed for bilinear sampling and mesh skirts inside the chunk without cross-chunk reads during sampling.
4. **Neighbour consistency:** After any edit to an edge sample, the duplicate on the neighbour must be updated in the same logical transaction (M02 may only support static data; still define the rule).
5. **Mesh seam prevention:** Identical edge sample values + identical triangulation order along the shared edge ⇒ positions match. Normals may still differ unless a shared normal policy is added later; M02 can accept normal discontinuities if positions match.
6. **Sampling at exact chunk boundaries:** `height_at` uses the closed sample grid; a query exactly on a boundary is defined and returns the shared sample value (or bilinear result using that sample). No ambiguity between “left” and “right” chunk for the scalar height.

### 4.4 Outside-bounds behaviour (resolve clamp vs error)

Split APIs by intent:

| API | Outside terrain horizontal bounds |
|-----|-----------------------------------|
| `height_at_checked` | Returns `Err(WorldCoordError::OutOfTerrainBounds)` |
| `height_at_clamped` | Clamps XZ to the valid sample rectangle, then samples (documented continuous extension) |

Do not provide a single ambiguous `height_at` that sometimes clamps and sometimes errors. Call sites choose. Tests cover both.

Vertical datum: samples are absolute Y in metres relative to the terrain elevation datum (§2.4). Queries do not “fail” for extreme Y; Y is the result, not an input domain for heightfields.

### 4.5 Storage `f32` vs sampling `f64` (F-04)

- **Store** heights as `f32` (metres) per sample to control memory.
- **Promote** to `f64` when reading for interpolation and when returning from the sampler API so intermediate bilinear math matches authoritative `WorldPos` precision.
- Interpolation algorithm (e.g. bilinear) is defined in `f64`. Results are **not** claimed bitwise identical across platforms (§7).

Illustrative interface:

```rust
pub struct TerrainBounds { /* min/max XZ in global metres */ }

pub struct HeightGrid { /* chunked or flat; sample spacing; bounds; f32 samples */ }

impl HeightGrid {
    pub fn height_at_checked(&self, x: f64, z: f64) -> Result<f64, WorldCoordError>;
    pub fn height_at_clamped(&self, x: f64, z: f64) -> f64;
    pub fn bounds(&self) -> TerrainBounds;
}
```

Prefer a concrete type in M02 over a trait object unless a second backend appears.

---

## 5. Input and camera integration (F-05)

### 5.1 Audit of actual M01 `src/input/mod.rs`

What exists today:

- `DesktopAction`: `RequestExit`, `PrimaryPointer`, `SecondaryPointer` only.
- `ActionState`: per-frame `just_pressed` / `pressed` / `just_released` for those actions.
- Mapping from `ButtonInput<KeyCode>` and `ButtonInput<MouseButton>` only (Escape, Left, Right by default).
- `TouchState`: contacts by Bevy touch `id`, with position and window; edges `just_started` / `just_ended` / `just_canceled`.
- **No** keyboard axis state (WASD), **no** mouse motion / cursor position delta, **no** mouse wheel, **no** accumulated pointer drag vector, **no** gesture recognizer.

Therefore M02-C **cannot** assume continuous camera input is already available from `ActionState`.

### 5.2 Missing input contracts for M02-C (document only; do not implement here)

These are gaps to fill in implementation slices, not present APIs:

**Desktop continuous input**

- Key held axes (e.g. forward/back/left/right) or a small `CameraInput` resource updated each frame.
- Pointer position in viewport pixels (from Bevy window/cursor APIs).
- Pointer delta (motion while button held) for orbit/pan.
- Wheel scroll delta for zoom.

**Multi-touch gestures**

- A **separate** gesture layer that reads `TouchState` and produces high-level events/deltas: pan (1-finger or midpoint), pinch scale, two-finger rotation.
- Must not mutate or replace `TouchState`; raw contacts remain the source of truth from M01.
- Gesture recognition stays out of the camera controller core so it can be tested and replaced.

**Camera controller input interface (illustrative)**

```rust
/// Presentation-only, filled by input systems; read by camera controller.
pub struct CameraControlInput {
    pub pan_xz: Vec2,          // m/s or frame delta in focus space — units TBD in impl
    pub orbit_yaw_pitch: Vec2, // radians delta
    pub zoom_delta: f32,       // multiplicative or additive — TBD
    // no Bevy Entity; no world mutation
}
```

Desktop and mobile systems both write into this (or an equivalent) after interpreting raw devices/gestures.

### 5.3 Camera architecture

- Single `Camera3d` entity; presentation component/resource e.g. `WorldCameraController { focus: WorldPos, distance: f32, yaw: f32, pitch: f32 }`.
- Controller reads `CameraControlInput` (or equivalent), updates focus/angles, writes `Transform`.
- Does **not** write authoritative simulation state.
- Desktop pan/orbit/zoom and mobile pan/pinch/rotate are both in scope for the milestone eventually; desktop path first is acceptable.

**Alternatives:** custom (recommended) vs copying Bevy examples / third-party crates (dependency cost; touch mismatch).

---

## 6. Chunking, scale parameters, and benchmarks (F-07)

### 6.1 Independent scale parameters

These must not be conflated:

| Parameter | Meaning | Typical M02 test values (illustrative only) |
|-----------|---------|-----------------------------------------------|
| `chunk_extent_m` | World-space side length of one chunk in XZ | 64, 128, 256, 512 |
| `terrain_sample_spacing_m` | Distance between adjacent height samples | 1, 2, 4, 8 |
| `zoning_cell_size_m` | Discrete gameplay/zoning grid (future) | e.g. 8; **not required in M02** |

`WorldConfig` (illustrative) should carry all three separately when zoning exists; M02 may omit zoning.

### 6.2 Corrected memory examples

Assume:

- Sample spacing = **1 m**
- Edge convention = **N intervals ⇒ N+1 samples** per axis (shared edges duplicated)
- Height = `f32` (4 bytes)

| Chunk extent | Intervals/axis | Samples/axis | Samples/chunk | Height memory/chunk |
|--------------|----------------|--------------|---------------|---------------------|
| 64 m | 64 | 65 | 4 225 | ≈ 16.5 KiB |
| 128 m | 128 | 129 | 16 641 | ≈ 65 KiB |
| 256 m | 256 | 257 | 66 049 | ≈ 258 KiB |
| 512 m | 512 | 513 | 263 169 | ≈ 1.00 MiB |

If sample spacing is 2 m, intervals and memory drop by roughly 4× (still with +1 edge). Always state spacing and edge convention when quoting memory.

### 6.3 Chunk coordinate and boundary ownership

- `ChunkCoord` from world via Euclidean division by `chunk_extent_m`.
- Chunk `c` covers half-open world range  
  `[c.x * extent, (c.x + 1) * extent) × [c.z * extent, (c.z + 1) * extent)`  
  in XZ, with **closed** sample storage including the max edge (duplicated with neighbour).
- Negative indices supported; tested.

### 6.4 Streaming lifecycle (prototype)

Unloaded → Loading → Ready → Unloading. Desired set from camera focus; per-frame budget. In-memory test maps are enough for M02.

### 6.5 Benchmark matrix (no preferred size without evidence)

Do **not** pre-select 128 m or 256 m as “the” size. M02-E should run a small matrix and record results:

| chunk_extent_m | sample_spacing_m | Map extent | Metrics |
|----------------|------------------|------------|---------|
| 64 | 1 | ≥ 2 km × 2 km | load/unload µs; resident chunks; sample throughput; frame time static + pan across ≥ 4 boundaries |
| 128 | 1 | same | same |
| 256 | 1 | same | same |
| 128 | 2 | same | same (spacing sensitivity) |

Tools: existing diagnostics + simple timers. **No invented numbers.** Pass criterion for the milestone: matrix executed and numbers recorded in notes; not a hard FPS target.

---

## 7. Determinism (F-06)

Distinguish two claims:

| Claim | M02 stance |
|-------|------------|
| **Data/query determinism** | Same height grid bytes + same query inputs ⇒ same algorithm path; results match within a documented tolerance on a given platform |
| **Bitwise cross-platform determinism** | **Not claimed** for `f64` bilinear (or any FP interpolation). Different libc/CPU/FMA can change ULPs |

**Proposed measurable tolerances for M02 tests**

- Exact equality for samples read at grid points (after `f32` → `f64` promotion).
- Bilinear at cell centres / known fractions: absolute error ≤ `1e-4` m relative to a reference computed in the test (or ≤ 1 ULP of the `f32` storage scale at that height)—pick one bound and use it consistently in tests.
- Round-trip `WorldPos` → `try_to_bevy_vec3` → `from_bevy_vec3`: document max absolute error at 0, 1 km, 10 km; assert within that envelope.

Fixed-point or integer height storage is **deferred** unless owner requires strict cross-platform bitwise identity in M02 (not justified by current scope).

---

## 8. Module boundaries and dependency direction

```
src/
  world/          # NO Bevy dependency
    mod.rs        # WorldPos, CellCoord, ChunkCoord, errors, bounds
    height.rs     # HeightGrid, sampling APIs
    chunk.rs      # ChunkCoord helpers, optional in-memory store
  camera/         # Bevy + world + input contracts
  selection/      # Bevy + world (picks only; no Entity in world APIs)
  input/          # existing M01; extended later for continuous/gesture contracts
  app/            # composition root
```

- `world` → std only (or minimal pure math).
- Presentation modules depend on `world`, never the reverse.
- Future simulation depends on `world` only.

---

## 9. Test strategy

| Area | Coverage |
|------|----------|
| Coordinates | `try_new` rejects non-finite; size validation; Euclidean floor across negative/positive/zero; integer overflow paths |
| f64↔f32 | Overflow error; round-trip error envelope at 0 / 1 km / 10 km |
| Origins | Map-local + global composition documented/tested for test maps |
| Height | Grid-point exactness; bilinear tolerance; `height_at_checked` vs `height_at_clamped`; exact boundary sample consistency between neighbour chunks |
| Chunks | Neighbours; negative indices; desired set around focus |
| Camera / selection | Controller does not mutate world resources; pick returns `WorldPos` without requiring `Entity` |

Headless unit tests for pure `world` logic. No GPU required for coordinate/height/chunk tests.

---

## 10. Performance benchmark plan

See §6.5 matrix. Metrics to record (not invent):

1. Height sample throughput (queries/s) for checked and clamped paths.
2. Chunk load/unload wall time for 1 / 9 / 25 chunks.
3. Frame time with static camera and with pan across boundaries (diagnostics on).
4. Resident memory estimate (explicit sample buffers and/or process RSS).

Acceptance: matrix run and numbers written down; no performance claim beyond the data.

---

## 11. Risks, owner decisions, unresolved items

### Decisions requiring owner approval

1. World unit = 1 metre (or alternate).
2. Global origin placement convention for the first playable maps (centre vs corner of playable AABB).
3. Authoritative precision: confirm `f64` positions + `f32` samples for M02.
4. Playable half-extent target for prototype vs “large-world” marketing claims.
5. Whether an ADR is mandatory before M02-A (recommended for unit + precision + origin).
6. Outside-bounds default policy preference for gameplay-facing code later (checked vs clamped); both APIs exist.
7. Whether strict cross-platform bitwise determinism is required in M02 (default: **no**).
8. Z-up only if external tooling demands it.

### Risks

- Collapsing map-local into global origin during load.
- Silent FP wrap/saturation in conversions.
- Mesh code treated as height source of truth.
- Camera work blocked on missing continuous input contracts.
- Premature generic spatial-query / Entity-coupled APIs.

### Unresolved technical uncertainty

- Exact triangulation/normal policy for mesh seams beyond matching positions (can be deferred past M02 height tests).
- Whether height **editing** is in M02 or only static/test grids.
- Final units for `CameraControlInput` deltas (metres vs normalised); decide at M02-C implementation with tests.

---

## 12. Implementation breakdown (M02-A … M02-E)

Only after **another** independent review and **explicit owner approval** of this revised proposal.

| Slice | Content | Acceptance criteria | Dependencies |
|-------|---------|---------------------|--------------|
| **M02-A** | `WorldPos` / `CellCoord` / `ChunkCoord`, checked APIs, errors, origin documentation, unit tests (non-finite, negatives, overflow, f32 limits) | Tests green; no Bevy types in `world`; no rendering | Owner approval of this doc |
| **M02-B** | `HeightGrid`, sample ownership rules, checked/clamped sampling, boundary consistency tests, f32 store / f64 sample | Independent of meshes; tolerances documented | M02-A |
| **M02-C** | Continuous input contracts + desktop camera controller; optional gesture layer reading `TouchState` | Explorable scene; camera does not mutate authoritative world; input gaps from §5.1 closed or explicitly scoped | M02-A, input extensions |
| **M02-D** | Screen→ground pick via Bevy `Camera::viewport_to_world` + height; `WorldPick` without domain `Entity` | Pick tests; no generic Entity spatial trait | M02-A/B, camera |
| **M02-E** | Chunk store lifecycle prototype; **benchmark matrix** §6.5 executed and recorded | Numbers in notes; negative chunks; independent scale params | M02-A/B |

Do **not** open an implementation PR for M02-A until this revised proposal passes independent review and owner approval.

---

## 13. ADR recommendation

Before M02-A code lands, propose ADR:

- **Title:** World coordinate system, unit, precision, and origins for M02+
- **Context:** Bevy Y-up RH; city-scale metres; sim vs presentation; map-local vs global.
- **Decision:** Y-up aligned with Bevy; 1 m unit; `f64` positions / `f32` samples / `f32` presentation; explicit map_origin; no floating origin in M02; tolerance-based determinism only.
- **Consequences:** Checked conversion APIs; revisit floating origin or fixed-point only with evidence.

Format per `docs/adr/README.md`.

---

## Review findings map (this revision)

| Finding | Section(s) addressed |
|---------|----------------------|
| F-01 Domain / Bevy boundary | §3, §5 selection API, §8, §12 M02-D |
| F-02 Safe coordinate APIs | §2.5 |
| F-03 Coordinate origins | §2.4 |
| F-04 Terrain samples / boundaries | §4.3, §4.4, §4.5 |
| F-05 Input/camera integration | §5.1, §5.2, §5.3, §12 M02-C |
| F-06 Determinism | §7 |
| F-07 Independent scale parameters | §6.1–§6.5, corrected memory table |

**Next step:** Independent re-review and owner approval. No M02-A implementation until then.
