# 0003: Light the model like a photo studio

Date: 2026-12-30

## Decision

The viewer lights the model with a gray room drawn in code, with five white panels, plus one directional light that casts shadows. The theme only changes the background.

- **Reflections:** the panels give metals something with a shape to reflect. Polished, satin and matte finishes are told apart by how sharp the panels look.
- **Flat metals:** a flat side sees a single spot of a far room, so it would look like matte paint. Flat sides of metal parts reflect a second studio instead, with soft lamps and gradients, as if it were close to the part and of its size. It is the same idea as moving a lamp next to a blade. `nearStudio.ts` finds the flat sides from how the normals change, so wood and curves keep the first studio.
- **Colors:** every light is gray, and `toneMapping.ts` leaves colors as they are, softening only what is too bright for the screen.
- **Shadows on the model:** one map of 2048 pixels, fitted to the model.
- **Shadow on the floor:** an image of how close the model is to each point, seen from below and blurred.
- Both shadows are drawn again only when the model changes, not when the camera moves.

## Ruled out

- **Neutral tone mapping of Three.js:** it subtracts a fixed amount from every channel, so a dark gray (`#202020`) looked black and shaded bronze turned olive.
- **`RoomEnvironment` of Three.js:** it does not let us choose where each panel is. Not tried.
- **A photo as environment:** it adds a file and its own tint. Not tried.
- **Shadow of the light on the floor:** it falls to one side, so it marks less where the model touches the floor. Not tried.

## Cost

Goal: at least 50 FPS with 100,000 triangles at 1280x800. It is met without lowering the quality. Each value is the median of three 30-second runs.

| Triangles | Movement | FPS | p95 frame | Frames over 33 ms | Synced frame |
|---|---|---|---|---|---|
| 10,000 | Orbit | 60.0 | 18 ms | 0% | 6.6 ms |
| 100,000 | Orbit | 59.8 | 18 ms | 0% | 9.7 ms |
| 100,000 | Drag a part, drawing the shadows in every frame | 55.1 | 25 ms | 0% | 15.2 ms |
| 500,000 | Orbit | 43.9 | 27 ms | 0% | 15.4 ms |

Before this change, under the same conditions, orbiting 100,000 triangles gave 60.0 FPS and a synced frame of 6.5 to 6.8 ms. Reflections, shadows on the model and shadow on the floor cost about 2 ms each while orbiting. Each cost is the time saved by turning off that effect alone, so they do not add up exactly.

In another round of three orbit runs, one dropped to 49 FPS; the other two gave 57 and 60. With a video playing in Firefox, orbiting fell to between 34 and 40 FPS, and the version without these lights to between 47 and 54.

With the near reflections of flat metals, measured on 2026-12-31 with the full resolution and the previous version in the same session:

| 100,000 triangles | Orbit | Drag a part |
|---|---|---|
| Without near reflections | 59.8 FPS | 55.4 FPS |
| With them | 59.2 FPS | 54.2 FPS |
| Worst case: every part is flat metal | 57.3 FPS | 51.1 FPS |

## Adaptive resolution

When moving the view or a part is slow, the viewer lowers its resolution little by little, and brings it back when the movement stops. `adaptiveScale.ts` decides and `AdaptiveResolution.tsx` applies it.

- **Start:** three windows of 20 frames in a row above 22 ms, about 45 FPS. The two slowest frames of each window do not count. A machine around the goal of 50 FPS is left alone.
- **Down:** 10% per window until reaching 20 ms per frame, never below half of the full resolution nor 0.75 pixels per point.
- **Back:** 250 ms after the last movement, one step per frame.
- **Back while moving:** after 6 smooth windows, about 2 s, it tries one step more. The screen limits the speed, so this is the only way to know whether there is room. If it is still smooth, it goes on up to the full resolution. If not, it goes back down, and each failed try doubles the wait, up to 48 windows. That is how the auto-rotation recovers when another program stops using the GPU.
- **When it does not help,** as on a screen of 30 Hz, it goes back to the full resolution. If that makes the frames slower, it lowers it again.
- While something moves, the viewer draws every frame. Otherwise, a slow hand on the mouse would look like a slow machine.

100,000 triangles, median of three 30-second runs, laptop plugged in and other programs closed. The load is a second copy of the benchmark drawing 100,000 triangles at the same time.

| Load on the GPU | Movement | Full resolution | Adaptive | Canvas at the end |
|---|---|---|---|---|
| None | Orbit | 60.0 FPS | 59.8 FPS | 2560x1600, never lowered |
| None | Drag a part | 55.0 FPS | 55.3 FPS | 2560x1600, never lowered |
| Second 3D app | Orbit | 29.6 FPS | 55.5 FPS | 1280x800 |
| Second 3D app | Drag a part | 26.7 FPS | 43.7 FPS | 1280x800 |

With that load, dragging does not reach the goal even at the lowest resolution: the shadows are drawn again in every frame, and their cost does not depend on the resolution of the view.

On battery the laptop is slower. Without load, orbiting gave 55 FPS and the resolution was not lowered; dragging gave 50 FPS at full resolution, and 58 after lowering it to 1866x1166.

The app was also checked frame by frame through 14 changes, in a build that pretended to be slow: no empty frame, and the edges of the model moved less than 0.2% of the width. The frame of a change took between 17 and 78 ms, including the time to read it for the check.

## Dragging the handles

Measured on 2026-12-31 in the real app, with the engine calculating each position. The view had 1460x1484 pixels, and its resolution was never lowered. Median of three 20-second runs.

| Model | Drag | FPS | p95 frame | Frames over 33 ms | Positions per second | Answer of the engine |
|---|---|---|---|---|---|---|
| Chest, 52 triangles | Move the whole group | 59.9 | 18 ms | 0.1% | 59.9 | 4 ms |
| 50 parts, 108,204 triangles | Move the whole group | 59.4 | 21 ms | 0.1% | 59.4 | 13 ms |
| 50 parts, 108,204 triangles | Turn the whole group | 59.1 | 22 ms | 0.1% | 59.1 | 13 ms |
| 50 parts, 108,204 triangles | Scale the whole group | 59.8 | 21 ms | 0.1% | 59.6 | 13 ms |
| 50 parts, 108,204 triangles | Move one part | 59.7 | 21 ms | 0.2% | 59.6 | 12 ms |

The view was smaller than in the tables above, so do not compare them.

## Conditions

Fedora 45, Intel HD Graphics 520, WebKitGTK, release build, laptop plugged in, `throughput-performance` power profile, canvas of 2560x1600 pixels, Firefox closed. Measured in a GNOME session without a physical screen, unlike the [stage 0 results](../stage-0-results.md), so compare only with the values on this page. To repeat it, follow the steps there.
