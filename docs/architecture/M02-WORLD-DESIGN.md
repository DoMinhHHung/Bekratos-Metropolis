# M02 World and Terrain — Architecture Design Proposal

**Status:** Discovery / design only. Not approved for implementation.
**Scope:** Coordinate model, terrain storage interface, camera architecture, selection/spatial queries, chunking analysis.
**Constraints:** No new dependencies without evidence; no Bevy upgrade; keep authoritative world data separate from rendering; simulation independent of render FPS; avoid premature abstraction; no gameplay/simulation/networking/persistence implementation.

Starting HEAD: `facd162b0d3e7614484adaf7a5ee9f3837ad122c` (main).

---

## 1. Current architecture audit

### Repository state (verified against source)

| Area | Current state |
|------|---------------|
| Entry | `src/main.rs` thin; calls `app::build_app().run()` |
| Composition | `src/app/mod.rs`: `DefaultPlugins` + `WindowPlugin`, `DesktopInputPlugin`, optional `RuntimeDiagnosticsPlugin`, single `Camera3d::default()` on Startup |
| Config | `src/config/mod.rs`: `DesktopConfig` (window / render placeholder / input / diagnostics). RenderConfig intentionally empty |
| Input | `src/input/mod.rs`: `ActionState` + `DesktopAction` (RequestExit, PrimaryPointer, SecondaryPointer); `TouchState` keyed by Bevy touch id; plugins capture enable flags at construction |
| Diagnostics | Fixed-tick counter on `FixedUpdate` only; frame diagnostics optional |
| World / terrain / camera controls / selection / chunks | **Absent.** No world types, no height data, no pan/orbit, no raycast selection, no chunk resources |
| Dependencies | Bevy 0.19 (feature-selected to avoid `zstd_rust`); no extra crates |
| Docs | `docs/architecture/OVERVIEW.md` states principles only; M02 checklist in `docs/milestones/M02-world.md` and roadmap |

### Relevant principles already recorded

- Authoritative city data separate from presentation.
- Simulation tick independent of render FPS.
- Data-oriented design guided by profiling.
- PC + mobile with platform-appropriate input.
- Significant decisions go into ADRs.

### Bevy 0.19.1 facts used

- Coordinate system: right-handed, **Y-up**, camera “forward” = **−Z** (documented on `Camera3d` / Transform direction helpers).
- `Transform` / `GlobalTransform` are `f32` (`Vec3`).
- `Camera::viewport_to_world` returns a `Ray3d` for screen → world rays (usable for selection).
- Default fixed timestep remains Bevy’s; project already measures fixed ticks separately from frames.

No floating-origin, double-precision transform, or large-world plugin is present. Adding one would be a new dependency decision.

---

## 2. World coordinate model

### 2.1 Axes and handedness

**Recommendation:** Align world coordinates with Bevy’s render space for the presentation layer:

- **+X** right
- **+Y** up
- **+Z** “into the screen” / south-ish if we adopt a map convention; camera looks toward −Z

Authoritative simulation may use the same axis names or a thin conversion layer; the conversion must be explicit and tested.

**Alternatives considered**

| Option | Pros | Cons |
|--------|------|------|
| A. Match Bevy (Y-up, RH, forward −Z) | Zero conversion cost for meshes/cameras; matches glTF/Bevy ecosystem after conversion options | City-builder mental model often “map XY, height Z” |
| B. Map-plane XY, height Z (Z-up) | Familiar for 2.5D city builders and many GIS tools | Requires continuous conversion to Bevy Transform; risk of bugs at boundaries |

**Recommended:** Option A for presentation and for the first authoritative types. Document a single `WorldPos` that is numerically identical to Bevy world space for M02. Revisit Z-up only if tooling or asset pipelines force it (owner decision).

### 2.2 World unit and real-world interpretation

**Recommendation (product decision required):** 1 world unit = **1 metre**.

Rationale (Cities: Skylines scale reference):

- CS1 cell ≈ 8 m; tile ≈ 1.92 km; full map ≈ 17.28 km.
- A 10–20 km playable extent is a realistic large-city target.
- 1 m unit keeps road widths, building footprints and citizen scales in human-readable numbers.

If the owner prefers a coarser grid (e.g. 1 unit = 1 m but zoning cells of 8 m), that is a higher-level design choice; the coordinate unit itself should still be metres.

### 2.3 Numeric representation and precision

**Authoritative simulation coordinates**

- Prefer a dedicated type, e.g. `WorldPos { x: f64, y: f64, z: f64 }` or `WorldPos(Vec3)` with documented precision rules.
- For city scale (≤ ~20 km), `f32` already has centimetre-level precision near the origin and still sub-metre precision at ±10 km. `f64` gives headroom and simplifies future larger maps or high-precision road geometry.

**Presentation / Bevy transforms**

- Remain `f32` `Transform` / `GlobalTransform`.
- Conversion: authoritative → presentation must be explicit (`WorldPos::to_bevy()` / `from_bevy()`).

**Alternatives**

| Option | Precision | Memory | Complexity | When needed |
|--------|-----------|--------|------------|-------------|
| A. `f32` everywhere | Adequate for ≤ ~10–20 km near origin | Lowest | Lowest | Prototype / M02 |
| B. `f64` authoritative, `f32` presentation | High | Modest | Thin conversion | Recommended baseline |
| C. Integer centimetres / millimetres + fixed-point | Exact, deterministic | Low–medium | Higher API surface | If determinism is critical early |
| D. Floating origin / grid (e.g. big_space) | Extreme scale | Extra systems | Dependency + integration | Later, if map size or camera distance demands it |

**Recommended for M02:** Option B (`f64` authoritative positions, `f32` for Bevy). Do **not** introduce floating origin or a new crate yet. Document the scale at which `f32` presentation error becomes visible and schedule a revisit.

### 2.4 Origin, negatives, bounds, overflow

- **Origin:** (0, 0, 0) at the centre of the playable map (or map corner—owner choice). Centre origin keeps magnitudes smaller and is friendlier to `f32` presentation.
- **Negative coordinates:** Fully supported. Chunk and grid conversion must use floor-division that is correct for negatives (Rust `div_euclid` / `rem_euclid`).
- **Bounds:** Soft playable bounds (e.g. ±8 km) enforced by systems, not by type. Hard clamp vs soft rejection is a product decision; prefer soft rejection + diagnostic for M02.
- **Overflow:** `f64` will not overflow at city scale. Integer chunk indices use `i32` (or `i64` if maps grow); document max chunk index.

### 2.5 Grid / cell conversion

Illustrative API (not implemented):

```rust
/// Authoritative world position (metres, Y-up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPos {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Discrete cell on a uniform grid (e.g. zoning or terrain sample).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellCoord {
    pub x: i32,
    pub z: i32, // horizontal plane; Y is height
}

impl WorldPos {
    pub fn to_cell(self, cell_size_m: f64) -> CellCoord { /* floor div, negative-safe */ }
    pub fn from_cell_center(cell: CellCoord, cell_size_m: f64) -> Self { /* ... */ }
    pub fn to_bevy(self) -> Vec3 { Vec3::new(self.x as f32, self.y as f32, self.z as f32) }
    pub fn from_bevy(v: Vec3) -> Self { Self { x: v.x as f64, y: v.y as f64, z: v.z as f64 } }
}
```

Cell size (e.g. 1 m, 2 m, 8 m) is a product parameter; keep it configurable and tested.

### 2.6 Authoritative vs presentation

| Concern | Authoritative | Presentation |
|---------|---------------|--------------|
| Types | `WorldPos`, `CellCoord`, terrain samples, future road nodes | `Transform`, meshes, camera |
| Schedule | Prefer FixedUpdate / fixed systems | Update / render |
| Precision | `f64` (or fixed-point later) | `f32` |
| Dependency | Must not read render FPS or camera | May read world for display only |

Camera and selection convert screen ↔ world via Bevy’s camera APIs, then map into authoritative `WorldPos`.

### 2.7 Large-world / floating origin

**Decision for M02:** Not required. City-scale maps stay within comfortable `f32` relative precision if the camera stays near the origin or the origin is recentred infrequently by design. Introduce floating origin (or `big_space`-style grids) only after measured precision problems or a product decision for continental-scale maps. Any such dependency needs an ADR and owner approval.

---

## 3. Terrain data

### Goals

- Height sampling that is deterministic given the same data + query.
- Independent of rendered meshes (meshes are derived views).
- Boundary behaviour defined (clamp, extrapolate, or error).

### Alternatives

| Option | Storage | Sampling | Pros | Cons |
|--------|---------|----------|------|------|
| A. Uniform height grid (`Vec<f32>` or chunked) | Dense | Bilinear / nearest | Simple, cache-friendly, deterministic | Memory for large maps; flat resolution |
| B. Sparse heightmap + default | HashMap / chunk map | Same | Memory for sparse maps | More complex neighbour logic |
| C. Procedural + seed only | None stored | Noise function | Tiny memory | Harder exact determinism across platforms; less editable |

**Recommended for M02 prototype:** Option A, chunk-backed uniform grid (see §5). Height stored as `f32` metres (or `f64` if matching `WorldPos`). Sampling interface:

```rust
pub trait HeightSampler {
    /// Height at world XZ; Y is up. Behaviour outside bounds is defined by implementor.
    fn height_at(&self, x: f64, z: f64) -> f64;
    fn bounds(&self) -> WorldBounds; // or Option
}

// Concrete prototype
pub struct HeightGrid {
    // origin, cell_size, width, depth, samples: Vec<f32> or chunk store
}
```

Meshes are built from samples in a **render-only** system; simulation never depends on `Mesh` assets.

**Boundary behaviour (proposal):** Clamp to edge height for continuous queries; return an explicit error or sentinel for “outside playable” when needed by gameplay later. Document and test both.

**Determinism:** Same grid + same query → same height on all platforms. Avoid platform-dependent noise unless seeded and fixed-point.

---

## 4. Camera architecture

### Goals

- Desktop: pan, orbit, zoom.
- Mobile: pan, pinch-zoom, rotate (two-finger).
- Input via existing `ActionState` / `TouchState` (extend actions; do not fold multi-touch into single-shot actions).
- Camera movement is presentation-only; does not drive simulation state.

### Proposal

- Keep the single `Camera3d` entity; add a small control component/resource, e.g. `WorldCameraController { focus: WorldPos, distance: f32, yaw: f32, pitch: f32 }`.
- Desktop mapping (illustrative):
  - Middle mouse / right-drag → orbit (yaw/pitch).
  - WASD / edge pan / middle-drag → pan focus in XZ.
  - Wheel → zoom distance (exponential or linear; clamp).
- Mobile: derive gestures from `TouchState` (two contacts → pinch scale + midpoint pan + relative angle for rotate). Gesture recognition stays in a presentation system; raw `TouchState` remains the source of truth from M01.
- Convert focus `WorldPos` → `Transform` each frame (or when dirty).
- No simulation system reads the controller.

**Alternatives**

| Option | Notes |
|--------|--------|
| Custom controller (recommended) | Full control, matches existing input style |
| Bevy pan-orbit examples / third-party | Faster start; dependency or copy risk; may not match touch model |

**Recommended:** Custom, thin controller wired to M01 input. No new dependency.

---

## 5. Selection and spatial queries

### Interfaces (illustrative)

```rust
/// Result of picking a point on the terrain / ground plane.
pub struct WorldPick {
    pub world: WorldPos,
    pub cell: Option<CellCoord>,
    pub hit_terrain: bool,
}

pub fn screen_to_ground(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    viewport_pos: Vec2,
    sampler: &impl HeightSampler,
) -> Option<WorldPick>;

/// Future extension points (stubs only in M02)
pub trait SpatialQuery {
    fn entities_in_radius(&self, center: WorldPos, radius_m: f64) -> impl Iterator<Item = Entity>;
    // roads, buildings, zoning later
}
```

- Use `Camera::viewport_to_world` → ray → intersect heightfield or y=0 plane.
- Selection state is a resource updated from pointer / primary touch; gameplay systems (future) consume authoritative positions, not screen coords.
- Keep selection logic free of road/building types; only stable position/cell APIs in M02.

---

## 6. Chunking and scalability

### Chunk coordinate model

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

impl ChunkCoord {
    pub fn from_world(pos: WorldPos, chunk_size_m: f64) -> Self { /* div_euclid */ }
    pub fn neighbors(self) -> [ChunkCoord; 8] { /* ... */ }
}
```

Negative coords supported via Euclidean division.

### Chunk size trade-offs

| Size (m) | Cells @ 1 m | Memory (height f32) | Typical use |
|----------|-------------|---------------------|-------------|
| 64 | 4k | ~16 KiB | Fine streaming, more churn |
| 128 | 16k | ~64 KiB | Balanced prototype |
| 256 | 65k | ~256 KiB | Fewer chunks, coarser load |
| 512 | 262k | ~1 MiB | Large maps, heavier spikes |

**Recommended starting point:** 128 m or 256 m chunks for the M02 prototype; measure load/unload and sample cost. Cell size for terrain can differ from zoning cell size later.

### Boundary ownership

- Each chunk owns samples for `[min, max)` in XZ; neighbour lookup uses explicit `ChunkCoord` arithmetic.
- Shared edges: define owner (e.g. min-x, min-z owns boundary) to avoid double work when stitching meshes.

### Streaming lifecycle (prototype only)

States: Unloaded → Loading → Ready → Unloading. Camera focus drives a “desired set” of chunks; a system loads/unloads with a budget per frame. No async asset pipeline required for height grids in M02 (in-memory generation or static test map).

### Memory / performance

- Budget: e.g. max N resident chunks; document measured resident set.
- Avoid allocating meshes for unloaded chunks.
- Simulation (future) should key off chunk coords, not mesh entities.

### Benchmark methodology (required for acceptance)

- Synthetic map of known size (e.g. 4 km × 4 km).
- Metrics: chunk load time (µs), resident memory, height sample throughput (samples/s), frame time with K chunks visible, camera pan across boundaries.
- Tools: existing diagnostics + simple timers; no new deps unless justified.
- Record numbers in the milestone notes; do not claim “scales” without data.

---

## 7. Module boundaries and dependency direction

Proposed layout (illustrative; not created in this task):

```
src/
  world/           # authoritative types only
    mod.rs         # WorldPos, CellCoord, ChunkCoord, WorldBounds
    height.rs      # HeightSampler trait + HeightGrid
    chunk.rs       # ChunkCoord helpers, optional ChunkStore
  camera/          # presentation
    mod.rs         # WorldCameraController, systems
  selection/       # presentation + thin conversion to WorldPos
    mod.rs
  app/             # wires plugins; depends on world, camera, selection
```

Dependency direction:

- `world` has **no** dependency on Bevy rendering, camera, or input.
- `camera` and `selection` depend on `world` + Bevy + existing `input`.
- Simulation (future) depends on `world` only.
- Rendering systems depend on `world` for data, never the reverse.

---

## 8. Proposed Rust types and public API (illustrative only)

See snippets above. Additional sketch:

```rust
#[derive(Resource, Debug)]
pub struct WorldConfig {
    pub cell_size_m: f64,
    pub chunk_size_m: f64,
    pub playable_half_extent_m: f64, // e.g. 8000.0
}

#[derive(Resource)]
pub struct ActiveHeightMap(pub Arc<dyn HeightSampler + Send + Sync>); // or concrete type in M02
```

Prefer concrete types in M02 over trait objects unless multiple backends appear.

---

## 9. Test strategy

| Area | Tests |
|------|--------|
| Coordinate conversion | `WorldPos` ↔ `CellCoord` / `ChunkCoord` at origin, positive, **negative**, and near boundaries |
| Precision | Round-trip `f64` → `f32` → `f64` error bounds at 0, 1 km, 10 km |
| Height | Deterministic sample at known grid points; bilinear continuity; outside-bounds policy |
| Camera | Controller updates focus/distance from synthetic input; no sim resource mutation |
| Selection | Screen centre → known ground point; miss when ray misses terrain |
| Chunks | Neighbour set; load set around focus; negative chunk indices |

Headless unit tests only for pure logic; no GPU requirement for coordinate/height/chunk tests. Integration tests that need a camera can use MinimalPlugins + manual `Camera` setup where feasible.

---

## 10. Performance benchmark plan

Measurable metrics for the M02 prototype:

1. Height samples/s (batch of 10k random queries).
2. Chunk load/unload wall time for 1 / 9 / 25 chunks.
3. Frame time (ms) with static camera and with continuous pan across chunk boundaries (diagnostics enabled).
4. Resident chunk memory (process RSS or explicit allocator accounting if easy).

Pass criteria for “scale assumptions benchmarked”: numbers recorded for at least one map size ≥ 2 km × 2 km and one camera path that crosses ≥ 4 chunk boundaries. No hard FPS target in M02; evidence only.

---

## 11. Risks, unresolved questions, owner decisions

### Decisions requiring owner approval

1. **World unit:** Confirm 1 unit = 1 metre (or alternate).
2. **Origin placement:** Map centre vs corner.
3. **Authoritative precision:** `f64` vs pure `f32` vs fixed-point for M02.
4. **Playable map extent** target for the prototype and for “large-world” claims.
5. **Whether an ADR is required** before coding M02-A (recommended for coordinate + precision choices).
6. **Chunk size** default for the first prototype.
7. **Z-up vs Y-up** if any external tool chain is planned soon.

### Risks

- Silent product-scale assumptions (map size, cell size) leaking into types.
- Introducing floating origin or a crate too early.
- Camera or selection systems writing into simulation state.
- Negative-coordinate bugs in chunk/cell math.
- Mesh generation accidentally becoming the source of truth for height.

### Unresolved questions

- Exact zoning cell size vs terrain sample spacing (can differ).
- Whether height edits are required in M02 or only static/test maps.
- Mobile gesture feel targets (sensitivity, inertia)—defer to UX pass.

---

## 12. Proposed implementation breakdown (M02-A … M02-E)

Only after this document is reviewed and approved.

| Slice | Content | Acceptance criteria | Dependencies |
|-------|---------|---------------------|--------------|
| **M02-A** | Coordinate types, conversion, bounds, unit tests (incl. negatives) | Tests green; docs for unit/origin/precision; no rendering | Owner approval of §2 |
| **M02-B** | Height grid + `HeightSampler`; deterministic samples; boundary tests | Interface stable; independent of meshes | M02-A |
| **M02-C** | Camera controller (desktop pan/orbit/zoom) using M01 input | Explorable test scene; camera does not touch sim state | M02-A, existing input |
| **M02-D** | Screen → world pick; selection resource; basic spatial query stub | Pick tests; future-ready API without roads/buildings | M02-A/B, camera |
| **M02-E** | Chunk coord model, load set around focus, benchmark harness + numbers | Benchmarks recorded; negative chunks; streaming lifecycle prototype | M02-A/B |

Mobile gesture mapping can land in M02-C as a follow-up or a thin M02-C2 once desktop path is solid. Touch remains based on `TouchState`.

Do **not** open an implementation PR for M02-A until owner approval of this proposal (and any required ADR).

---

## 13. ADR recommendation

Propose a short ADR **before** M02-A lands:

- **Title:** World coordinate system, unit, and precision for M02+
- **Context:** Bevy Y-up RH; city-scale metres; sim vs presentation split.
- **Decision:** Y-up aligned with Bevy; 1 m unit; `f64` authoritative / `f32` presentation; no floating origin in M02.
- **Consequences:** Conversion helpers required; revisit if map size or measured precision demands grids/floating origin.

Format per `docs/adr/README.md`.

---

## Handoff summary

| Item | Value |
|------|--------|
| Starting HEAD | `facd162b0d3e7614484adaf7a5ee9f3837ad122c` |
| Final HEAD (after this doc commit) | *to be filled by push* |
| Files changed | `docs/architecture/M02-WORLD-DESIGN.md` (this file) |
| Research sources | Bevy 0.19 Transform/Camera3d docs and coordinate discussions; Cities: Skylines map scale wiki; big_space (deferred); project AGENTS/README/OVERVIEW/DEVELOPMENT/MILESTONES/M02 |
| Alternatives considered | Y-up vs Z-up; f32 vs f64 vs fixed; dense vs sparse vs procedural height; custom vs third-party camera; chunk sizes 64–512 m; floating origin now vs later |
| Recommended decisions | Bevy-aligned Y-up; 1 m; f64 auth / f32 present; dense chunked height; custom camera on M01 input; no new deps; no floating origin in M02 |
| Owner approval needed | Unit, origin, precision, map extent, ADR, chunk default, Z-up if tooling requires |
| Risks | Scale assumptions, early deps, sim/presentation bleed, negative coords |

**Next step:** Owner review. After approval (and optional ADR), implement M02-A only.
