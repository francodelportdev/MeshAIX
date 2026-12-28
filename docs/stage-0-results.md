# Stage 0 results

Final measurements of the risk test, taken on 2026-12-28 on Linux. Stage 0 checks that Tauri, Three.js and a Rust engine work together before building on them.

## Criteria

| Criterion | Result | Evidence |
|---|---|---|
| Shows a mesh created in Rust and sent in binary | Met | The viewer loads it through the MAIX format, without JSON |
| Shows a cut made with Manifold | Met | A 1 m cube with a 0.5 m square hole: closed mesh, 0.75 m³. See [decision 0002](decisions/0002-manifold-rust.md) |
| Compiles on Linux | Met | Fedora 45 and Ubuntu 22.04 |
| Turns smoothly on Linux: at least 50 FPS with 100,000 triangles at 1280x800 | Met | 60.0 FPS |

Windows is measured in stage 5, before publishing there.

## Rendering benchmark

Same method, scene and canvas size as the first measurement in [decision 0001](decisions/0001-keep-tauri.md). Each value is the median of three 30-second runs.

| Triangles | Measurement | FPS | p95 frame | Frames over 33 ms | Synced frame |
|---|---|---|---|---|---|
| 10,000 | First | 60.0 | 18 ms | 0% | 4.5 ms |
| 10,000 | Final | 60.0 | 18 ms | 0% | 4.5 ms |
| 100,000 | First | 60.0 | 18 ms | 0% | 5.2 ms |
| 100,000 | Final | 60.0 | 18 ms | 0% | 5.2 ms |
| 500,000 | First | 57.7 | 20 ms | 0% | 13.0 ms |
| 500,000 | Final | 58.3 | 19 ms | 0% | 12.8 ms |

The results match. The small gain at 500,000 triangles is within what the open programs could explain.

## Loading a mesh from Rust

Target: less than 200 ms from asking Rust for a mesh of 100,000 triangles until its first frame. All 36 loads met it.

The mesh is a torus that goes through the same path as any part: solid, flat shading, MAIX, binary response, decoding and `BufferGeometry`. It takes **10.8 MB**. The app was opened three times, with 12 loads each. The first load of each one also compiles the shaders.

| Load | First frame |
|---|---|
| First after opening | 179, 196 and 196 ms |
| Later loads, median of 33 | 152 ms |
| Later loads, slowest | 171 ms |

Median time when each step of the later loads ends, counted from the request:

| Step | Ends at |
|---|---|
| Built in Rust | 6 ms |
| Encoded as MAIX | 11 ms |
| Received by the interface | 97 ms |
| Decoded and validated | 102 ms |
| First frame | 152 ms |

The two Rust steps are timed inside the command, so they do not include the time the request takes to arrive. The first frame counts until the GPU finishes and the next screen refresh starts.

### What to watch

- The first load passes by only 4 ms in the worst case, so a slower machine may miss the target.
- About 86 of the 152 ms go into moving the bytes from Rust to the interface, so size matters most. Flat shading repeats every vertex; sharing them on smooth surfaces in stage 1 will make those meshes smaller.
- The time of a cut is not included, only creating the mesh.

## Conditions

Fedora 45, GNOME on Wayland, Intel HD Graphics 520, Mesa 26.2.8, WebKitGTK 2.54.3, Tauri 2.13.1. Release build, laptop plugged in, `throughput-performance` power profile, canvas of 2560x1600 pixels.

One condition changed: VS Code and Firefox were open in the first measurement and closed in the final one. Only one machine was tested.

## How to repeat it

```bash
VITE_BENCHMARK=fps bun run tauri build --no-bundle
./target/release/meshaix

VITE_BENCHMARK=load bun run tauri build --no-bundle
./target/release/meshaix
```

Each one starts by itself and prints its results in the terminal. Without `VITE_BENCHMARK`, both can be started from the buttons in the app. The code is temporary and is removed when stage 1b starts.
