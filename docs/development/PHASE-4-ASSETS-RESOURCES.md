# Phase 4 — Asset & Resource Pipeline

**Status:** PHASE 4.1 COMPLETE; PHASE 4.2 COMPLETE; PHASE 4.3 COMPLETE; PHASE 4.4 COMPLETE; PHASE 4.5 PARTIAL  
**Branch:** main  
**Prerequisite:** Phase 3 — World, ECS & Scene  
**Goal:** Import source assets into validated CPU-side engine data, then resolve persistent resource identities into safe runtime handles.

## Architecture decisions

- Introduce a dedicated zyne-assets crate for asset import and CPU-side asset representations.
- Keep zyne-core limited to stable ResourceId, typed Handle<T>, and generic runtime slot storage. Do not add filesystem, format, registry, or GPU dependencies to core.
- Keep importers independent from ECS and GPU APIs. Importers produce validated CPU data; zyne-graphics remains responsible for GPU allocation and upload.
- Persist ResourceId, resource kind, project-relative source path, and importer settings. Never persist runtime handles, slot indices, GPU objects, or pointers.
- AssetRegistry owns persistent metadata only. ResourceStorage<T> owns typed runtime values and validates handle index plus generation.
- AssetCache<T> owns lifecycle state and maps a stable ResourceId to one typed runtime handle. Each cache instance accepts exactly one ResourceKind.
- Keep metadata persistence separate from runtime storage. Runtime storage and cache lifecycle state do not serialize handles or slot coordinates.
- Preserve the workspace MSRV at Rust 1.85. Pin dependencies where necessary; do not upgrade MSRV implicitly through a transitive dependency.
- Start with glTF 2.0 / GLB 2.0. Keep unsupported features explicit rather than silently dropping data.

## Implementation sequence

### 4.1 Asset import foundation

- [x] Add zyne-assets crate with CPU-side asset data types and glTF importer.
- [x] Import glTF 2.0 JSON and GLB 2.0 containers from local paths.
- [x] Extract triangle mesh primitives into engine-owned positions, optional normals/UV0, and normalized u32 indices.
- [x] Decode embedded and referenced images into engine-owned pixel buffers.
- [x] Preserve source mesh, primitive material, and image indices/names where available.
- [x] Validate required position data, index bounds, attribute lengths, finite values, triangle index counts, and image dimensions/byte lengths.
- [x] Return explicit errors for malformed documents, unsupported required extensions, and unsupported primitive topology.
- [x] Add fixture coverage and verify importer behavior on Windows/Linux CI.
- [x] Verify dependency resolution and Cargo.lock with --locked on the local environment and Windows/Linux CI.

### 4.2 Persistent resource registry

- [x] Define resource metadata using ResourceId, resource kind, normalized project-relative source path, and importer settings.
- [x] Register, find, rename, move, and remove metadata without changing identity on rename/move.
- [x] Reject duplicate IDs and conflicting source ownership according to an explicit policy.
- [x] Persist registry metadata independently of runtime objects using versioned RON documents.

### 4.3 Typed runtime resource resolution

- [x] Implement generic typed runtime slots using Handle<T>.
- [x] Validate both slot index and generation on lookup, mutation, and removal.
- [x] Increment generation on release and reject stale handles after slot reuse.
- [x] Keep handle construction private to zyne-core storage implementation.
- [x] Retire slots instead of wrapping a generation counter at its maximum value.
- [x] Keep persistent metadata and runtime slot storage separate.
- [x] Validate formatting, strict Clippy, locked workspace tests/checks, and Windows/Ubuntu CI.

### 4.4 Asset cache and lifecycle

- [x] Implement explicit Unloaded, Loading, Loaded, and Failed states.
- [x] Add a typed AssetCache<T> that validates ResourceId and ResourceKind against AssetRegistry.
- [x] Prevent duplicate loading/completion for the same resource ID within one typed cache.
- [x] Store CPU-side runtime values through ResourceStorage<T> and expose typed handles/accessors.
- [x] Preserve failure diagnostics and support explicit retry.
- [x] Unload resident values, invalidate their runtime handles, and preserve persistent registry metadata.
- [x] Reject invalid lifecycle transitions and missing or mismatched registry entries.
- [x] Complete local formatting, strict Clippy, locked workspace tests/checks, and Windows/Ubuntu CI validation. User-reported local validation after the Phase 6 closure passed formatting, strict locked workspace Clippy, locked workspace tests (277 passed, 0 failed, 2 ignored), locked workspace check, and `git diff --check`; CI #827 also passed on Ubuntu and Windows.

### 4.5 Scene resource references — PARTIAL

Implemented in the current scene/runtime code:
- [x] Persist `ResourceId` references in scene entity documents and RON; legacy documents without optional references remain loadable.
- [x] Resolve registered mesh references through the asset registry and typed CPU mesh cache during scene rendering.
- [x] Resolve material and diffuse texture references through registry and typed caches, with explicit missing, wrong-kind, and not-loaded errors.
- [x] Keep runtime handles and GPU objects out of RON scene documents.
- [ ] Report missing or wrong-kind mesh references explicitly. Current mesh-instance collection filters by registered `ResourceKind::Mesh`; a missing mesh registry entry can be silently omitted. Replace this silent filtering with a contextual resolution error and regression tests.

Phase 4.5 remains partial until missing-mesh-reference handling is explicit and tested.

## Phase 4.1 acceptance criteria

- A minimal valid GLB fixture imports at least one mesh primitive.
- A glTF fixture with external buffer/image references resolves paths relative to its source file.
- Position, normal, UV, and index data are extracted when present.
- Missing optional attributes are represented as absent, not fabricated.
- Invalid indices, non-finite values, malformed files, and unsupported required extensions fail explicitly.
- Image width, height, pixel format, and bytes are available without creating GPU resources.
- Unit tests, formatting, strict Clippy, locked workspace checks, and Windows/Ubuntu CI pass.
- No change to the Rust 1.85 MSRV; the workspace still declares rust-version = "1.85".

**Validation note:** The current GitHub Actions workflow uses the stable Rust toolchain. Local and CI --locked checks passed, and dependencies are pinned according to the Rust 1.85 compatibility policy. A dedicated CI run using the exact Rust 1.85 toolchain is still recommended to verify the MSRV explicitly.

## Phase 4.4 lifecycle contract

- Loading is explicit and caller-driven: begin_loading, then complete_loading or fail_loading. The cache does not own filesystem I/O or importer execution.
- A cache instance is typed for one ResourceKind. Different asset kinds use separate typed cache instances.
- Failed resources retain a diagnostic string. retry_loading transitions Failed back to Loading and clears the previous diagnostic.
- unload removes the runtime value and invalidates its Handle<T>; the AssetRegistry entry remains intact.
- Runtime handles, lifecycle state, and failure diagnostics are transient and are never serialized.
- Asynchronous loading, automatic eviction, dependency scheduling, and hot reload remain deferred until required by measured workloads.

## Dependency policy

- Use the stable gltf 1.4.1 API with only the features required by the importer.
- The glTF import feature depends on the image 0.25 series. Pin image to 0.25.9 to keep the Rust 1.85 compatibility policy; do not allow image 0.25.10 (Rust 1.88) to enter the lockfile.
- Commit Cargo.lock updates generated by Cargo and verify with --locked in CI. Phase 4.4 introduces no new external dependencies.

## Deferred

- Material authoring and PBR rendering: Phase 5.
- Scene hierarchy and prefab instantiation: later scene/editor phases.
- Animation and skinning runtime: later animation phase.
- GPU resource upload and device lifecycle: zyne-graphics.
- Hot reload and advanced cache eviction: only after the basic pipeline is stable.
