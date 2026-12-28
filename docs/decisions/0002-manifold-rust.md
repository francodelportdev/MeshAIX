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

## Limits

Only a subtraction between boxes was tested. Stage 1 must cover curved shapes, union, intersection and larger meshes.
