# Stage 1 results

Checked on 2026-12-30. Stage 1 builds the geometry engine: recipes, parts placed on each other, UVs, sizes and warnings, still without an agent.

The three models are [treasure-chest.json](../examples/treasure-chest.json), [tavern-table.json](../examples/tavern-table.json) and [sword.json](../examples/sword.json), written by hand. The simpler `chest.json` and `table.json` stay as the examples of `SPEC.md`.

## Criteria

Every row is checked by a test in `crates/meshaix-scene/tests/stage_1_models.rs`, so it stays true.

| Criterion | Result | Evidence |
|---|---|---|
| A chest, a table and a sword written by hand in JSON give closed and correct meshes | Met | In the 25 parts, every edge joins exactly two triangles and the volume is positive. No warnings. Looked at in the app from several sides |
| When the height of the chest changes, the lid stays on it | Met | The body goes from 0.32 to 0.5 m. The lid, its straps and the lock plate follow |
| When the tabletop gets wider, the legs keep their distance from the edges | Met | From 1.6 to 2 m, the four legs stay at 12 cm |
| Turning the base turns the whole group | Met | Every point of the three models turns with the base, without warnings |
| A part separated on purpose gives a warning without blocking | Met | Lid, battens and blade moved away: `floating` |
| A part covered on purpose gives a warning without blocking | Met | Hasp, leg and gems inside a box: `overlap` |

The hashes of the three models are also compared on Fedora, Ubuntu and Windows in CI.

## The models

| Model | Parts | Triangles | JSON, compact | JSON, as in the file | Size in meters |
|---|---|---|---|---|---|
| Chest | 10 | 4,080 | 3,579 characters | 7,261 | 0.88 x 0.58 x 0.56 |
| Table | 10 | 3,472 | 3,610 characters | 7,034 | 1.6 x 0.8 x 0.78 |
| Sword | 5 | 2,996 | 1,573 characters | 3,250 | 0.22 x 0.05 x 0.97 |

Prettier adds the spaces and line breaks of the files. An agent would write something closer to the compact form.

## Time to appear

From sending the request until the first frame with the whole model, in the app. The engine column is `set_parts` alone, with its checks, measured apart.

| Model | Median | Slowest | First after opening the app | Engine alone, median |
|---|---|---|---|---|
| Chest | 149 ms | 174 ms | 147, 172 and 174 ms | 67 ms |
| Table | 98 ms | 109 ms | 122, 117 and 113 ms | 28 ms |
| Sword | 109 ms | 124 ms | 119, 110 and 101 ms | 43 ms |

The app was opened three times, with 12 loads of each model. The median and the slowest use the 33 loads after the first ones. Release build on Fedora 45. The measuring code was temporary and is not in the repository.

## What was hard to write

An AI model will find the same problems. They are sorted by how much they are likely to matter.

1. **Sizes that depend on other parts.** `place` moves parts but never resizes them. The apron, the stretchers and the crossbar have lengths calculated by hand from the position of the legs. With a taller chest, the lid goes up but the corner irons and the body straps stay short, and nothing warns about it.
2. **`on` uses the box around a part, not its surface.** The ends of the sword guard curve up, so a blade placed `on` it starts in the air, over the tips. It needed an offset of -0.03 m, calculated from the profile.
3. **Turning profiles.** `extrude` always goes up. The lock plate and the guard face the front, so they need `"rotation": [90, 0, 0]`, and one must know that Y of the profile becomes the height. A strap in the shape of a U needed two turns, so it was replaced by simple bars. `axis`, which cylinders already have, would avoid this in `extrude` and `revolve`.
4. **Repeated recipes.** The four legs are the same shape written four times, and the right stretcher and the right handle are copies too. That is 34 % of the table. A change to a leg must be sent four times, and it is easy to forget one.
5. **Tapered shapes.** The blade is made of two cones with four sides, turned 45 degrees and flattened by the `scale` of the union around them. It works, but it is a trick that is hard to guess. `loft`, in stage 1c, solves it.
6. **Curved lids.** The lid is a cylinder cut by a box. Its radius and center come from the width and the height with some geometry. With 14 sides, the real height is also a little less than the radius says.
7. **Parts that must sink a little.** Bars, handles and the lock overlap their base by 3 to 10 mm so they look attached. Each offset is chosen by hand, with a sign that depends on the side.
8. **One material per part.** Rivets that belong to a strap cannot have another color. Parts must be split by material from the beginning.
9. **Four symmetric copies.** They need a `mirror` inside another one, and the shape must be written in the right quarter.
10. **Hard edges.** Without `edge_radius`, only shapes made from a profile can have cut corners, like the tabletop. It arrives in stage 1c.

What was easy: all the parts were accepted on the first try, `wall` and `linear_array` saved many calculations, and `place` with `before` and `after` was enough for everything that hangs from a side. The author knew the engine well, so a model that only reads the guide will make more mistakes. The first separated leg of the tests also gave no warning, because the stretchers still held it to the rest.

## After stage 1: recipe shortcuts

The numbers above are from the first version of the models. Points 1, 3 and 4 were changed later, and the three models were written again:

- `extrude` and `revolve` have `axis`, so the lock plate, the guard and the pommel need no `rotation`.
- `same_as` uses the recipe of another part, with an optional `mirror`. The table has one leg and three copies, and one stretcher and its copy. The chest has one handle and its reflection.
- When a part changes its size, the response lists the parts that follow it, with their sizes. Their sizes still do not change by themselves. In the chest, the corner irons and the body straps now follow the body instead of the base, so a taller body lists them.

| Model | JSON, compact, before | After | Smaller by | JSON, as in the file, before | After |
|---|---|---|---|---|---|
| Chest | 3,579 characters | 3,435 | 4 % | 7,261 | 6,895 |
| Table | 3,610 characters | 2,428 | 33 % | 7,034 | 4,411 |
| Sword | 1,573 characters | 1,555 | 1 % | 3,250 | 3,228 |

`same_as` is what saves text. `axis` saves almost nothing, but it avoids the turn that was hard to think of. The models look the same and have the same parts and triangles.
