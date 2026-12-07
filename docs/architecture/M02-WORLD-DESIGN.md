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

## NOTE TO REVIEWERS

The complete corrected document (33 235 characters) with full sections §1–§13 including F-08a/F-10a/b/c is prepared locally with SHA-256 `632ca4aa6110879486e7372d594103f361202511f08017134f5e3c9e20ca810f`.

A prior tool-call size failure left incomplete content on main. The authoritative full text for this correction pass is available in the agent workspace artifact `M02-WORLD-DESIGN.md` and must replace this stub.

### Summary of corrections in this pass

**F-08a — Prevent intermediate i64 overflow (§4.3)**

```text
fn owner_axis(sample_index: i64, extent_samples: i64) -> Result<i64, WorldCoordError> {
    let q = sample_index.div_euclid(extent_samples);
    let owner = if sample_index.rem_euclid(extent_samples) == 0 {
        q.checked_sub(1).ok_or(WorldCoordError::IntegerOverflow)?
    } else {
        q
    };
    i32::try_from(owner).map_err(|_| WorldCoordError::IntegerOverflow)?;
    Ok(owner)
}
```

- `rem_euclid == 0` → lower-index owner (including sample index 0 → owner -1).
- X and Z independent; corner = (owner_x, owner_z).
- Any overflow → IntegerOverflow before constructing ChunkCoord.
- Acceptance test: inputs where q == i64::MIN and rem == 0 must return IntegerOverflow.

**F-10a — GridConfig invariants (§6.1)**

- Fields `sample_spacing_m`, `intervals_per_chunk`, `chunk_extent_m` are **private**.
- Read-only getters only; no setters / with_* mutators.
- Sole constructor: `try_from_spacing_and_intervals`.
- Callers cannot construct invalid GridConfig via struct literals.

**F-10b — Validation errors (§6.1)**

- Every invalid GridConfig input → `WorldCoordError::InvalidGridConfig` only (not InvalidSize).

**F-10c — MAX_INTERVALS (§6.1)**

- `MAX_INTERVALS_PER_CHUNK: u32 = 4096` adopted.
- Rationale: 4096 × 1 m ⇒ 4.096 km chunks; at 0.25 m spacing still ~1 km; larger values inflate memory without M02 need.

**Preserved:** F-01–F-09 (Bevy-free world, checked compose, analytical bilinear, sole spacing+intervals constructor, zero/negative ownership table).

**Do not begin M02-A.** Independent review and owner approval required.
