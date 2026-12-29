# Architecture

## Modules

| Path | Role |
|---|---|
| `crates/meshaix-geometry` | Geometry engine. Does not depend on Tauri or the interface |
| `src-tauri` | Desktop app. Exposes the engine to the interface as Tauri commands |
| `examples` | Recipes shown in the viewer. `tests/examples.rs` checks that they give the same mesh on every platform |
| `src/viewer` | Reads engine meshes and shows them with Three.js |
| `src/benchmark`, `src-tauri/src/benchmark.rs` | Temporary benchmarks, see [stage 0 results](stage-0-results.md) |

The root `Cargo.toml` is a workspace, so Rust commands run from the repository root and build into `target/`.

## Mesh data flow

1. `parse_shape` reads a JSON recipe and checks every value. A `RecipeError` says which field is wrong, what it got and shows a valid example.
2. `build_solid` turns the shape into a `Solid` in meters, with Z up. It has shared vertices and no display data. Round shapes and `revolve` come from `lathe`, which turns a profile around Z. `Contour` checks the outlines of `extrude` and `revolve` with whole nanometers, so rounding cannot hide a crossing.
   Nested shapes are built from the inside out. A `BuildError` says which part of the recipe leaves nothing or cannot be combined.
3. A `BooleanBackend` combines solids. `ManifoldBackend` is the only code that uses `manifold-rust`, see [decision 0002](decisions/0002-manifold-rust.md).
4. `flat_shaded_mesh` turns the result into a `Mesh`, with one normal per face to keep edges sharp and box-projected UVs, one tile per meter.
5. `encode_maix` writes it in the MAIX binary format.
6. The `shape_mesh` command does all of this outside the interface thread and returns the bytes as a binary response, without JSON.
7. `decodeMaix` validates them and returns typed arrays over the same buffer.
8. The viewer loads the arrays into a `BufferGeometry`. A single root node converts Z up to Y up.

Rotations match `THREE.Euler` with order `XYZ`. Rust and TypeScript are tested against the same `transforms.json`. Quarter turns are exact, so rotated faces can still coincide.

## MAIX format, version 1

Internal format for the viewer and the cache. Little-endian, with every block aligned to 4 bytes.

| Block | Type | Count |
|---|---|---|
| Magic `MAIX` | 4 bytes | 1 |
| Format version, vertex count, index count | `u32` | 3 |
| Positions | `f32` | 3 per vertex |
| Normals | `f32` | 3 per vertex |
| UVs | `f32` | 2 per vertex |
| Indices | `u32` | index count |

Readers reject a wrong magic or version, any length other than the one the header implies, and indices outside the vertex range.

The Rust and TypeScript readers are tested against the same `cube.maix`, whose values are listed in `cube.json`. Both live in `crates/meshaix-geometry/tests/fixtures`.
