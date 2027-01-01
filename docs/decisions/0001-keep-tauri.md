# 0001: Keep Tauri for the desktop app

- Date: 2026-12-26
- Status: accepted. Linux is the main platform; the Windows measurement moved to stage 5

## Context

On Linux, Tauri renders through WebKitGTK, whose WebGL performance was a risk for the 3D viewer. The alternative was Electron, which bundles Chromium.

Target: at least 50 FPS with 100,000 triangles at 1280x800.

We would switch to Electron if Tauri missed the target after tuning and Chromium was at least 1.5 times faster, or if Tauri had hangs or visual glitches we could not fix.

## Decision

Keep Tauri. It reached 60 FPS at the target level without tuning, and the owner saw no flicker or tearing.

## Measurements

The scene has 50 separate parts with PBR materials, two directional lights and an orbiting camera. Each value is the median of three 30-second runs, after a 5-second warm-up. Synced frame time is the average of 60 extra frames that wait for the GPU, so the 60 Hz limit does not hide the cost.

Canvas of 1280x800 CSS pixels, used for the decision:

| Triangles | Engine | Pixels drawn | FPS | p95 frame | Frames over 33 ms | Synced frame |
|---|---|---|---|---|---|---|
| 10,000 | Tauri | 2560x1600 | 60.0 | 18.0 ms | 0% | 4.5 ms |
| 10,000 | Electron | 3200x2000 | 60.1 | 16.7 ms | 0% | 9.3 ms |
| 100,000 | Tauri | 2560x1600 | 60.0 | 18.0 ms | 0% | 5.2 ms |
| 100,000 | Electron | 3200x2000 | 60.0 | 16.7 ms | 0.06% | 10.8 ms |
| 500,000 | Tauri | 2560x1600 | 57.7 | 20.0 ms | 0% | 13.0 ms |
| 500,000 | Electron | 3200x2000 | 51.8 | 33.3 ms | 16% | 18.7 ms |

Maximized window, informative only:

| Triangles | Engine | Pixels drawn | FPS | p95 frame |
|---|---|---|---|---|
| 100,000 | Tauri | 3072x1536 | 60.0 | 18.0 ms |
| 100,000 | Electron | 1920x924 | 60.1 | 16.7 ms |
| 500,000 | Tauri | 3072x1536 | 58.4 | 19.0 ms |
| 500,000 | Electron | 1920x924 | 60.0 | 16.7 ms |

Conditions: Fedora 45, GNOME on Wayland, Intel HD Graphics 520, Mesa 26.2.8, WebKitGTK 2.54.3, Tauri 2.13.1, Electron 45.8.2 (Chromium 156). Release build, laptop plugged in, `throughput-performance` power profile, VS Code and Firefox open.

## Limits

- **This does not show which engine is faster.** Each one used a different pixel density: at 1280x800 Electron drew 56% more pixels, and maximized Tauri drew about 2.7 times more. The results only show that Tauri meets the target on this machine.
- **Windows is not measured yet.** Tauri uses WebView2 there, a different engine, so these results do not apply. Linux is the main platform, so stage 0 closed with the final Linux measurement, see [stage 0 results](../stage-0-results.md). Windows must meet the same target in stage 5, before publishing there.
- Only one Linux machine and GPU were tested.

## Temporary code

`src/benchmark/`, with its fixed-size canvas, and `src-tauri/src/benchmark.rs` existed only for the stage 0 measurements. They were removed when stage 1b ended, along with the benchmark buttons and the `VITE_BENCHMARK`, `VITE_FILL_WINDOW` and `VITE_MAX_PIXEL_RATIO` build options. The Windows measurement in stage 5 can recover them from the Git history.
