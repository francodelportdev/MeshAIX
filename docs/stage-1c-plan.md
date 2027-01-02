# Stage 1c plan

More shapes, moved ahead of the rest of stage 2 because they are what limits the look of the models now. This document is the plan, and `SPEC.md` has the fields. Each task goes in its own branch and is confirmed before the next.

## Order

The owner approved this plan on 2027-01-02, with changes that are already included here. The split goes first, so every new shape is born in its place. The rest is sorted by how much each one should improve the 10 fixed requests.

| # | Branch | What | Helps most | Helps too | Risk |
|---|---|---|---|---|---|
| 1 | `refactor/build-by-family` | `build_geometry` split by family of shapes, with the same results | None, it only moves code | | Low |
| 2 | `feat/rounded-edges` | `edge_radius` in `box` and `cylinder`, also with `wall` and `open` | chest, table, cart, house, lantern | sword, barrel, boat | Medium |
| 3 | `feat/smooth-profiles` | `smooth` in `extrude` and `revolve` | barrel, bell, shield | lantern, sword, table | Low |
| 4 | `feat/loft` | `loft`, and the check of shapes that cross themselves | boat, sword | cart, lantern | Medium |
| 5 | `feat/sweep` | `sweep` | lantern, chest, boat | bell, sword, cart | High |
| 6 | `feat/extrude-taper-twist` | `top_scale` and `twist` in `extrude` | sword, table | lantern, cart, house | Low |
| 7 | `feat/rounded-extrusions` | `edge_radius` in `extrude` | sword, shield | table, chest, house | High |
| 8 | `feat/path-array` | `path_array` | chest, boat | shield, cart | Low |
| 9 | `feat/teach-new-shapes` | The examples of the guide, trimming it and measuring it | All | | Medium |
| 10 | `docs/stage-1c-results` | Measures, and the same requests before and after | | | |

The order is a judgment, not a measure. It comes from the second conversations with DeepSeek (sword, chest, boat and house): 71 of the 153 operations that it wrote, counting retries, were a `box`. Every one of them has edges that no real object has. Curves come next, because the model faked them: it crossed two outlines for the blade and the hull, and cut cylinders for the lid.

## What every shape must do

Each task is ready only when its shape has all this, as the current ones:

- A closed mesh that never crosses itself, and a volume that is checked against a known one.
- Smooth normals, with the 22.5° rule: a smaller turn looks smooth and a larger one is an edge. `edge_radius` is the exception: it is always smooth, because its steps turn 45°.
- UVs in meters, with one seam at the back. Exact on flat faces and on surfaces that bend only one way. On the rest, the unrolling that distorts the least, and the test writes down how much.
- It works inside `union`, `subtract`, `intersect`, `mirror` and the arrays, with a stretched `scale`, and as a tool of a cut.
- The limits of a part: 50,000 triangles, 256 shapes, 256 points and 5 s. Triangles are counted before building.
- The same bytes on Fedora, Ubuntu and Windows, with `libm` for every function that is not exact.
- Random recipes: each one gives a good mesh or an error, and never a broken mesh.
- A shape that crosses itself is an error, and is never accepted in silence.
- An error with the path, the value, the limit for that shape and a short example that works.
- The model can use it from the same branch: a few lines in the guide, about 150 tokens, and the description of the tools if it names shapes. What the guide says against it, such as "There are no rounded edges", goes away, and the shape leaves the list of the test that forbids it.

## The JSON

The rules, so a small model writes it right the first time:

- Nothing is required if it can be worked out. No directions, no normals and no angles between points.
- One name for one idea: `profile`, `axis`, `height`, `segments` and `smooth` mean the same everywhere.
- What the engine can fix without doubt is fixed: the direction of an outline, its first point, and a first point that is repeated at the end.
- What has a doubt is an error. Nothing is changed in silence.
- An `edge_radius` that does not fit is not an error, because the intention is clear. The engine uses the largest one that fits, and the answer says which.

| Shape | JSON | Typical mistake | Answer |
|---|---|---|---|
| Rounded box | `{ "op": "box", "size": [0.8, 0.5, 0.05], "edge_radius": 0.01 }` | `"edge_radius": 0.04` | Warning: `edge_radius: 0.04 m does not fit in this box, so 0.025 m was used. Nothing to fix` |
| Rounded cylinder | `{ "op": "cylinder", "radius": 0.1, "height": 0.02, "edge_radius": 0.005 }` | `"edge_radius": 0.02` | Warning: `edge_radius: 0.02 m does not fit in this cylinder, so 0.01 m was used. Nothing to fix` |
| Rounded extrusion | `{ "op": "extrude", "profile": [[0, 0], [0.2, 0], [0, 0.1]], "height": 0.03, "edge_radius": 0.004 }` | `"edge_radius": 0.02` | Warning: `edge_radius: 0.02 m does not fit in this outline, so 0.015 m was used. Nothing to fix` |
| Smooth outline | `{ "op": "revolve", "profile": [[0, 0], [0.1, 0], [0.13, 0.1], [0.08, 0.25], [0, 0.25]], "smooth": true }` | A curve that crosses another side | `profile: with "smooth", the curve after point 2 crosses the one after point 4, counting from 0. Add a point between them, or move them apart` |
| Sweep | `{ "op": "sweep", "profile": { "circle": 0.01 }, "path": [[-0.1, 0, 0], [0, 0, 0.08], [0.1, 0, 0]], "smooth": true }` | A point with two numbers | `path[1]: must be a list of 3 numbers, got [0,0.08]` |
| | | A bend that is too tight | `path: the bend at point 1 is too tight for a profile that reaches 0.01 m from its center. Use a smaller profile, or points farther apart` |
| Loft | `{ "op": "loft", "axis": "y", "sections": [{ "at": 0, "point": [0, 0.1] }, { "at": 0.4, "profile": [[-0.1, 0], [0.1, 0], [0.15, 0.1], [-0.15, 0.1]] }] }` | Another number of points | `sections: the lists of points need the same number of points, and sections[0] has 4, sections[1] has 4 and sections[2] has 5` |
| | | Sections out of order | `sections[2].at: must be more than the one before, 0.4, got 0.3` |
| Taper and twist | `{ "op": "extrude", "profile": { "rectangle": [0.05, 0.05] }, "height": 0.7, "top_scale": 0.6, "twist": 90 }` | `"top_scale": -1` | `top_scale: must be a number from 0 to 10, got -1` |
| Along a path | `{ "op": "path_array", "count": 8, "path": [[0, 0, 0], [0.2, 0, 0.1], [0.4, 0, 0]], "smooth": true, "shape": { "op": "sphere", "radius": 0.01 } }` | `"step"` or `"radius"`, from other arrays | `step: unknown field, use only: op, position, rotation, scale, shape, path, count, smooth` |

Every error ends with `Example:` and the JSON of its row, like today. A warning has no example.

## Decisions

1. **`loft` takes `axis`, and `at` instead of `z`.** `SPEC.md` had `z`, with sections only from the floor up. A hull is long from front to back, so it would have to be drawn lying down and then turned, and turning is what models get wrong. With `"axis": "y"` each section is drawn as seen from the front, as in `extrude`.
2. **A section can be a `point`, only the first or the last one.** Blades and bows end in a point. DeepSeek had to write widths of 0.4 mm to fake one.
3. **`smooth` keeps the corners that turn more than 65°.** Without this, the flat bottom of a vase would bulge, and there would be no way to say where a corner is. Tried outside the repository with seven outlines and a limit of 60°: the vase of `SPEC.md` keeps its four corners and its sides curve, a square stays a square and an octagon becomes round. A hexagon turns 60°, so there rounding decided, and the limit has to be higher. The vase has a corner of 67°, so there is little margin on the other side. So a regular hexagon ends up round with `smooth`. To keep it, leave `smooth` out, or use a `cylinder` with 6 `segments`. `SPEC.md` says it, a test fixes it, and the guide says it in one line.
4. **`top_scale` and not `taper`.** `"taper": 0.3` can mean two opposite things. `top_scale` is the size of the far end, as `top_radius` in `cone`, and 0 ends in a point. Both it and `twist` turn around the center of the box of the outline, and not around the origin, so an outline that is not centered does not slide sideways.
5. **The rim of an open end is rounded too, up to half of the wall.** The plan had it flat, but then `edge_radius` would do nothing in a ring, which is a `cylinder` with `wall` open at both ends. The inside follows the outside to keep the same wall, and its corners are sharp when the radius is not larger than the wall.
6. **`edge_radius` does not go with `top_scale` or `twist`.** The three together multiply the cases, and no request needs it. It is an error that says so.
7. **`edge_segments` is how many steps each rounded edge has**, 2 by default and from 1 to 8. It is another field because `segments` in a `cylinder` already counts its sides.
8. **The recipe keeps the `edge_radius` that was written.** If the shape grows later, the radius that was asked for fits again. The warning goes in the answer of the `set_parts` that sent the shape, and in the line of warnings of the chat. It does not appear again when opening the project.
9. **A section of a `loft` can be points, a circle or a rectangle, all mixed.** The engine gives the circles and rectangles the points they need, and adds points on the straight sides of a list without changing its form. Two lists with a different number of points are an error.

## How each one is built

- **Rounded box:** built directly, with flat faces, quarter cylinders and eighths of a sphere. Two steps for each quarter make 92 triangles, instead of 12, so 24 planks are about 2,200. The flat faces keep their exact normal and only the rounded edge blends from one to the other, so nothing looks inflated. Booleans would be slower.
- **Rounded cylinder:** its profile goes through `lathe`, which already has the UVs and the seam. Today it averages the normals where two sides meet, which tilts a flat cap a little, so here it takes the exact ones. It adds 8 triangles for each side of the cylinder.
- **Smooth outline:** a centripetal Catmull-Rom curve, which goes through every point and makes no loops between two of them. It becomes a `Contour`, so the checks of today find the crossings. The errors name the point that the user wrote, not the one of the curve.
- **Sweep:** the profile moves with a frame that turns as little as possible, so it never flips where the path is vertical. Straight corners are cut in the middle of the angle.
- **Loft:** joins each point with the same one of the next section. The engine picks the first point of each section that twists it the least. A circle or a rectangle is divided at the same parts of its perimeter as its neighbors, and always keeps its corners. A rectangle next to a list of 4 points joins corner with corner.
- **Taper and twist:** the walls of `extrude` in several layers, one for each 10° of twist.
- **Rounded extrusion:** rounds the corners that point outwards, and then draws smaller outlines towards each end. The corners that point inwards stay sharp.
- **Along a path:** the same path as `sweep`. The copies are at the same distance along it, from the first point to the last, and turn with it.

## Risks

| Risk | Where | What to do |
|---|---|---|
| A shape that crosses itself has a closed mesh, so today's checks accept it, and a cut of it is wrong without any error | 4 to 7 | Measured below: `has_self_intersections` finds them and is fast enough. Every new shape of these tasks goes through it, once and before it is copied or cut |
| The smaller outlines of a rounded extrusion collapse in narrow places, and finding the largest radius that fits is part of the same problem | 7 | It is the hardest one to do well. If random recipes still fail, ship it only for outlines without inward corners, and say so in the error |
| Hollow shapes with rounded rims have many cases: the wall, the open ends and the radius | 2 | Test every combination of `open` with a radius smaller, equal and larger than the wall, and with one that does not fit |
| Two steps look coarse on a large radius, seen from the side | 2 | The guide says to raise `edge_segments` only there |
| A circle joined to a list of points may look uneven | 4 | Look at circle to square, circle to a long rectangle, and circle to a list of 6 points before closing the task |
| A curve leaves the box of its points. In the trial, 3 mm in half a meter | 3 | The answer already gives the real size. Test that it never crosses the axis of a `revolve` |
| UVs on surfaces that bend both ways cannot be exact | 2, 4, 5 | The same as in spheres today: the least distortion, written down in the tests. It is not seen until stage 3 has textures |
| More triangles: slower to build, and `union` grows with them | 2 | Measure the three examples before and after. The goal of 100,000 for a model stays, and one example must have every box rounded |
| The model rounds everything, or uses `loft` for what a `box` does | 2 to 9 | The guide says when not to use each one |
| The guide grows. It has 6,078 tokens now | 2 to 9 | Each task reports the new count. Task 9 leaves it in 7,000 at most, by removing the tricks that the new shapes replace |
| A build from before this stage cannot open a project with the new shapes | All | Nothing is published yet, so the version of the format does not change |
| Other hashes in the old examples | 1 to 8 | Not expected. If one changes, the task stops and says why |

## The check of shapes that cross themselves

Measured on 2027-01-02, before starting `loft`, with a temporary program outside the repository: `has_self_intersections` of `manifold-rust` 0.19.10, on tubes that follow a path. Release build, on an Intel i5-6300U, the median of 7 runs.

| Triangles | Clean shape | Crossed shape |
|---|---|---|
| 284 | 3 ms | Less than 1 ms |
| 2,108 | 17 ms | 2 ms |
| 10,300 | 70 ms | 8 ms |
| 51,324 | 350 ms | 50 ms |

- It found every crossing: a path that crosses itself, a bend tighter than its tube and a hairpin. The library accepted all of them as valid meshes, so without this check nobody would know.
- Two arms 1 mm apart are fine. Two arms whose faces touch count as crossed, so they are an error too.
- It costs about 7 µs for each triangle, so it is used always and not only in doubtful cases.
- It cannot be cancelled while it works. With the limit of 50,000 triangles, a part could end about 0.4 s after its time limit on this laptop.
- It says that there is a crossing, but not where. The checks of the outline and the bends go before, because their errors name the point.

## Left out

- **Hollow `loft` and `sweep` with `wall`.** An inner wall of the same thickness is a hard problem. A smaller copy inside `subtract` does it, and the guide shows it.
- **Joining two lists with a different number of points.** It needs a guess, and a bad guess looks broken.
- **A path that closes, and a profile that changes along a `sweep`.** `torus`, and `box` and `cylinder` with `wall`, cover most rings. If the results ask for it, a size for the end is the first one to add.
- **`edge_radius` in `cone` and after a cut.** A `revolve` with `smooth` does the first one. The second one needs to find edges in any mesh, which is another project.
- **Flat cut edges**, a radius for each edge, and a different `top_scale` for each axis.
- **Curves with control points.** Small models place them badly. Points that the curve goes through are enough.

## The guide, in task 9

Each shape already has its few lines by then. This task:

- Replaces the tricks that have a shape now: crossed outlines only when `loft` cannot do it, and bars between two points with `sweep` instead of angles.
- Says what to round and how much: what a hand touches, about 5 % of the smallest side.
- The examples use the new shapes, and still cannot look like the 10 requests. The test that checks it stays, and the one that forbids the operations of this stage is removed, because its list is empty.
- Measures the tokens of the guide, before and after.
- The `quality` command and the conversations of the app show if the new shapes are written right the first time. The errors that repeat are fixed before closing the stage.

## Ready when

- A chest with rounded edges, a hull with `loft` and a handle with `sweep`, written by hand in JSON, give closed meshes without strange shadows, seen in the app in both themes.
- The same for a tapered and twisted bar, a rounded outline and a row along a path.
- The owner repeats the chest, the sword, the boat and the house with the same model and level of reasoning, and compares the pieces, the time, the tokens, the failed tools and the score with the ones before this stage.

Then stage 2 goes on with `feat/live-parts`.
