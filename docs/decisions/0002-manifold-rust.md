# 0002: Cut solids with manifold-rust

- Date: 2026-12-28
- Status: accepted

## Context

The engine needs a library to combine solids. Two crates bring Manifold to Rust: `manifold-rust`, a port in pure Rust, and `manifold3d`, which compiles the original C++ library.

## Decision

Use `manifold-rust`, pinned to 0.19.10. It passed the tests in `crates/meshaix-geometry/tests/boolean.rs`: closed meshes, exact volume and area, identical bytes when repeated, and cuts flush with the faces of the cube. It needs no C++ compiler or CMake on any platform.

The version is pinned because a new one may change the resulting meshes. Update it on purpose and run the tests.

## Ruled out

`manifold3d` remains the alternative if `manifold-rust` fails later. Only `ManifoldBackend` would change, because every other module uses the `BooleanBackend` trait.

## Results in stage 1

`tests/combined_shapes.rs` covers union, intersection and subtraction between curved shapes. A temporary test on 2026-12-28 also combined 4,000 random pairs, many with matching or rotated faces. Every mesh was closed and the volumes agreed within 1e-12 m³.

The library adds shapes one by one, which gets slow with many. `ManifoldBackend` joins the tools in pairs and cuts once: 200 spheres take about 0.6 s in a release build.

The library keeps the number of the original face of every triangle, which smooth normals need. In 4,500 random operations, all 1.4 million triangles kept the right one. After nested cuts, 7 of 7.1 million named a wrong face, so `Surfaces` checks each triangle against its face and shades the wrong ones flat.

Carrying the normals inside the library was ruled out. It mixed some of them up where a solid touches itself.

The library can be cancelled from another thread while it works, which the time limit of a part needs. In 116 cancelled operations, the longest took 25 ms more than its limit.

## Known limits

Shapes that are rotated one by one and then placed against each other may keep a hidden wall between them. Rounding moves their faces apart by less than a nanometer, so the library does not see them touch. `Transform` corrects this only when coordinates are whole nanometers, which is usual without rotation or with quarter turns. To avoid it, join the shapes first and rotate the result, or let them overlap a little.
