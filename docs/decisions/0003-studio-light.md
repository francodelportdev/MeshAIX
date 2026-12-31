# 0003: Light the model like a photo studio

Date: 2026-12-30

## Decision

The viewer lights the model with a gray room drawn in code, with five white panels, plus one directional light that casts shadows. The theme only changes the background.

- **Reflections:** the panels give metals something with a shape to reflect. Polished, satin and matte finishes are told apart by how sharp the panels look.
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

If a slower machine needs it, the first thing to lower is the resolution while something moves: at a pixel ratio of 1.5 instead of 2, orbiting and dragging both stay at 60 FPS.

## Conditions

Fedora 45, Intel HD Graphics 520, WebKitGTK, release build, laptop plugged in, `throughput-performance` power profile, canvas of 2560x1600 pixels, Firefox closed. Measured in a GNOME session without a physical screen, unlike the [stage 0 results](../stage-0-results.md), so compare only with the values on this page. To repeat it, follow the steps there.
