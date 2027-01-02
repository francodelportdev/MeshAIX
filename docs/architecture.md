# Architecture

## Modules

| Path | Role |
|---|---|
| `crates/meshaix-geometry` | Geometry engine. Does not depend on Tauri or the interface |
| `crates/meshaix-scene` | Parts of a model, with their names, aliases and IDs. Uses the engine to build them. Does not depend on Tauri or the interface |
| `crates/meshaix-project` | Saves and opens `.meshaix` files, and keeps the drafts and the recent files. Does not depend on Tauri or the interface |
| `crates/meshaix-agent` | Lets an AI model change the open model with the tools of the app. Has the `quality` command. Does not depend on Tauri or the interface |
| `src-tauri` | Desktop app. Exposes the engine to the interface as Tauri commands |
| `examples` | Example recipes: a shape, or a list of `parts`. The Examples menu shows some of them, and the tests use them all. `names/` has the names of their parts in other languages, and `materials.json` their materials. `changes/<example>/` has requests that change its parts. `tests/examples.rs` checks that they give the same mesh on every platform |
| `src/connection` | The window to connect a model, and the saved connections |
| `src/examples` | The models of the Examples menu |
| `src/header` | Top bar of the app, with the project menu |
| `src/project` | Opens, saves and recovers projects, with their dialogs and notices |
| `src/i18n` | Texts in each language, one JSON file per language |
| `src/layout` | The main screen: header, side panels and viewport |
| `src/theme` | Color tokens, fonts and the picked theme |
| `src/viewer` | Reads engine meshes and shows them with Three.js |

The root `Cargo.toml` is a workspace, so Rust commands run from the repository root and build into `target/`.

## Mesh data flow

1. `parse_shape` reads a JSON recipe and checks every value. A `RecipeError` says which field is wrong, what it got and shows a valid example.
2. `build_solid` turns the shape into a `Solid` in meters, with Z up. It has shared vertices, and each triangle knows its flat face and which way the surface looks at its corners. Corners that look the same way are smooth, and the others are sharp. `axis` turns `extrude` and `revolve` after building them along Z, like the round shapes. Those and `revolve` come from `lathe`, which turns a profile around Z. `Contour` checks the outlines of `extrude` and `revolve` with whole nanometers, so rounding cannot hide a crossing.
   `Transform` places every point and removes rounding errors, so faces that should touch share the same coordinates. `repeat.rs` makes the copies of `mirror`, `linear_array` and `radial_array`, which are then joined like any union.
   `limits.rs` holds the limits of a part. Shapes and levels are counted first, and triangles before each operation. A timer stops the running operation when the time is up, and `Cancellation` stops it from another thread, so a bad recipe never blocks the app.
   Nested shapes are built from the inside out. A `BuildError` says which part of the recipe leaves nothing or cannot be combined.
3. A `BooleanBackend` combines solids. `ManifoldBackend` is the only code that uses `manifold-rust`, see [decision 0002](decisions/0002-manifold-rust.md). It numbers the faces, and `Surfaces` uses those numbers to give each cut triangle the normals and the texture of its original face.
4. `shaded_mesh` turns the result into a `Mesh`. Equal vertices are stored once.
5. `encode_maix` writes it in the MAIX binary format.
6. The `part_mesh` command returns the bytes of one mesh as a binary response, without JSON. It is empty if a later request already replaced that mesh.
7. `decodeMaix` validates them and returns typed arrays over the same buffer.
8. The viewer loads the arrays into a `BufferGeometry`. A single root node converts Z up to Y up.

### UVs

One UV unit is one meter of surface. Each shape makes its UVs with its triangles, and cuts and copies carry them along.

- `texture.rs` lays flat faces with `planar_uv`. `Surroundings` goes down the recipe with the scales and turns around each shape, so its texture is measured at its final size and its seam ends up at the back.
- `unroll.rs` lays the walls of `lathe`. A cylinder becomes a strip and a cone becomes a fan, both exact. Walls curved both ways use the option with the lowest worst distortion. A sphere keeps the length of its rings and its area, but the texture leans more towards the back. A torus or a barrel becomes a strip that stretches a little.
- A face left by a cut is seen from the other side, so its texture is flipped. `mirror` flips each piece of texture along the axis of the reflection.
- A recipe with a different `scale` on each axis is exact for boxes, extrusions, cylinders and turned shapes that stay round. Elliptical cones, and shapes turned inside a stretched one, are approximate.
- The scale of a part is not in its mesh. The viewer repeats the texture by that scale, and the export must do the same.

Rotations match `THREE.Euler` with order `XYZ`. Rust and TypeScript are tested against the same `transforms.json`. Quarter turns are exact, so rotated faces can still coincide.

## Parts

`Scene::set_parts` creates or changes parts from a JSON request. It checks every name, reference, recipe and material first, then builds the shapes, and replaces the list of parts only at the end. If one part fails, nothing changes and the `SceneError` says which part and why.

A part that is not in the request keeps its mesh. Copies of the scene share the meshes, so copying one is cheap.

- `form.rs` holds a recipe with its mesh and its solid. A part with `same_as` shares the recipe and the mesh of its original, and `mirror` reflects only its solid, which is the one used to place it and to look for warnings. Changing the original gives the new form to every copy, each one after its original. Deleting it makes the first copy the original of the others.
- `scene.rs` also lists the `followers`: the parts that follow one with a new size and kept their own.
- `alias.rs` makes the alias: lowercase, without accents, words joined with hyphens. Letters of other scripts stay. A reference to a part goes through the same, but an ID means only itself.
- `place.rs` reads `place` and finds a position from the limits of the part and its base. `on` is stored as the same alignment written with `to`.
- `layout.rs` rejects circles, and places every part after its base. The `Frame` of a part is the frame of its base joined with its own, so a group moves, turns and scales together without touching any mesh.
- `transform.rs` applies `transform_part`. It only changes the `Adjustment` of a part, which is kept apart from the recipe and the place. The adjustment is measured in the recipe coordinates of the base, and the scale is taken around the point that touches the base. That is why a group stays together when a recipe changes later. When a part changes its base, its own turn and scale are recalculated so it looks the same.
- `checks.rs` looks for parts that float or are hidden inside others, after every change and in the whole model. It uses the real surfaces, because a turned or hollow part does not fill its box. `SurfaceTree` measures distances and is kept until a part moves. `ManifoldBackend` measures shared volumes, only for parts whose boxes overlap enough. The checks never block a change, and stop after 1 s or when the request is cancelled. A response has up to 10 warnings, with the parts that changed first.
- `layout.rs` places the parts on their bases. `Groups` tells which ones follow which. It is found once for each change, because looking for it again for every part froze the largest models.
- `edit.rs` has the list of changes, `Edit`, and the ones that do not touch shapes: material, name, visibility, deleting, placing on the floor and resetting.
- `suggestion.rs` writes how to fix a warning, with a `place` that leaves the part exactly where it touches.
- `id.rs` makes random IDs. They have an underscore and aliases never do, so they cannot be confused.

`SceneQueue` applies requests one by one on its own thread, in the order they arrive. Each one starts from the result of the previous one and gets its own answer, so a failure does not stop the next ones. It works on a copy, and the open model can be read meanwhile.

- `edit_scene` adds a change to the queue. Every change goes through it, whoever asks for it: the user, and the agent through its `Work`.
- `SceneQueue::start_work` gives a `Work`, the only one that can change the model while it exists: the queue refuses everything else with `agent_working`, before adding it. The changes that were already waiting are applied first. `finish` makes one step of everything, and `cancel` stops the current change and goes back to the exact model before, without touching the history. If a `Work` is dropped, it finishes, so a failure never leaves the model blocked.
- `undo` and `redo` go through the same queue. `History` keeps up to 100 copies of the model from before each step. Copies share their meshes, so a step only costs memory when it makes a new one. A request that fails, is cancelled or leaves the model as it was adds no step.
- `preview_transform` tells where a move, turn or scale would leave each part, with the same code as the real change. It works on a copy, apart from the queue, and does not look for warnings, so it can follow the mouse. While it answers, the interface keeps only the last request.
- `cancel_opening` stops the model that is opening. It has its own `Cancellation`, so the changes of the model on screen stay in the queue. While the agent works, opening a model is refused.
- `open_parts` cancels everything and starts a new model. It empties the history. It takes the materials as `set_material` requests, and can take the names of the parts in another language: `names.rs` changes them in the request, with the references between parts, before anything is built.

These commands only add to the queue, because Tauri may start async commands out of order. The answer arrives through a channel, and has only the version of the model where the request is done. What changed goes through `watch_scene`, described below, with the parts that changed or moved: their pose in the model, material, name and visibility. `order` lists every part, so the viewer knows which ones were deleted and where a restored one goes. `Scene::report_changes` compares two models, so undoing answers the same as any change. An error has a code, which the interface explains in plain words, and its detail in English. Parts with the same mesh have the same `mesh_id`, so `useScene` asks once for each one that is not on screen yet. The viewer reflects the mesh of a copy with a negative scale. Once parts have textures, those of a copy must repeat backwards, or they would read mirrored.

### Viewer

- **Drawing:** a frame is drawn only when something changes, or while the auto-rotation is on.
- **Camera:** `navigation.ts` connects the mouse to the camera, and gives the same moves to the buttons. `OrbitControls` of Three.js orbits and pans. The zoom is ours: it moves the camera and its target towards the point under the pointer, so that point stays in place and the camera never goes through the surface.
- **Handles:** `handles.ts` has the calculations: where the handles of the selected part are, which one is under the pointer and what a drag changes. `handleControl.ts` listens to the mouse before the camera and the selection, and keeps the shortcuts away during a drag. `PartHandles.tsx` draws them. They use the same `useTransformPreview` as the inspector, so both always show the same.
- **Framing:** `framing.ts` finds the distance from the corners of the box of each part. `openedModels` of `useScene` changes when another model opens, and only then the viewer frames it. A new window size frames it again only if the user has not moved the view. The parts list frames one part through the same `Navigation`.
- **Selection:** `useScene` keeps the ID of the selected part. When the open example is translated, its parts get new IDs, so the selection moves to the part in the same position and the camera stays.
- **Outline:** `edges.ts` finds the edges of a mesh once, when it is selected. It uses arrays of numbers instead of objects, so 50,000 triangles take about one frame. The shader of `SelectionOutline` always draws the sharp ones, and the others only where the surface turns away from the camera.
- **Light:** `ModelStage` puts the lights, the floor grid and the shadows around the model, with sizes that suit it. `studio.ts` draws the room that lights it and is reflected in it, `nearStudio.ts` the lights that flat metals reflect, and `contactShadow.ts` the shadow on the floor. The shadows are drawn again only when the parts change. Seen from below, the grid goes behind the model. An empty project shows the grid for a model of one meter. `AdaptiveResolution` lowers the resolution while moving is slow. See [decision 0003](decisions/0003-studio-light.md).
- **Colors:** `useToken` gives the color of a token to the 3D view, and follows the theme.

### How the changes reach the page

Every change that works gets the next version number, whoever made it, and goes to the page through a single channel, once and in order. `SceneQueue::watch` sends the whole model first, from the same thread that applies the changes, so nothing can fall between both. The start and the end of the work of the agent are versions too, without parts, because each of its changes is told apart. Every version says whether the agent works, also the whole model that a page gets when it loads, so the page cannot miss the start or the end.

`ModelFeed`, in `src/viewer/modelFeed.ts`, shows the versions one by one. It asks for the whole model again when a number is missing, when a change cannot be shown, or when the version of an answer does not arrive in 5 seconds. The meshes that are already on screen are not read again. If the whole model fails too, it explains the error and tries again with the next change.

When the page loads again, it gets the model that the engine has, with the version, and does not open the first example over it.

## Agent

`run_request` in `crates/meshaix-agent` sends a request of the user to a model and runs the tools it asks for, until it answers without tools. The message has the text, the selected part if it still exists, and a summary of the model. All of it is one `Work`, and it can be cancelled at any moment, also while it waits for the server. The app and the `quality` command share it. See [how to connect a model](providers.md).

- `client.rs` talks to a server with the chat format of OpenAI. It hides the key in everything that arrives, never follows redirects, and accepts `http://` only for the own computer. It tries again only if the server is busy or failed. See [decision 0005](decisions/0005-http-library.md).
- `stream.rs` joins an answer that arrives in pieces. It accepts a whole one too, for servers that do not send pieces. An answer that ends without saying why is a lost connection, and its tools never run.
- `activity.rs` says what the agent is doing, and with which part, also while the arguments of a tool are still arriving.
- `memory.rs` keeps the earlier requests as a short list of texts, up to about 3,000 tokens, and forgets the oldest ones. The open model goes apart and is never cut.
- `reason.rs` turns what a server answers, or why it does not, into a `Reason` that the interface can explain. Each provider has its own codes: OpenAI uses the status of a busy server for an account without balance, and OpenRouter can send an error inside a good answer.
- `check.rs` tests a connection with a short message that asks for a tool. If the server refuses it without saying why, the list of models tells whether the name is wrong.
- `tools.rs` has the closed list of tools. They go through the same queue, like the changes of the user. The answers leave out what only the viewer needs, to save tokens, and the one of `set_material` has no sizes.
- `arguments.rs` removes closing braces that are left over and a wrapper called `arguments`, which some models add. Anything with another meaning stays as it is, and fails.
- `conversation.rs` is the loop, with its limits: 20 steps, 3 failures in a row of `set_parts` and 200,000 tokens. The server can report more tokens than expected, so the last answer may go slightly over the limit. An answer that was cut never runs its tools.
- `guide.md` has the instructions. It asks for the detail of a finished object, in two passes, and has short recipes for what models get wrong. The tests build all its recipes. Its examples cannot look like the requests that measure the quality, and a test checks it, also in the errors of the tools.

The text of a model is always data: it chooses a tool by name from the list, and never a file or a command. `one_line` removes the control characters before showing it in a terminal.

The `quality` command sends the fixed requests of `SPEC.md` and saves each result as soon as it ends. It is not part of the app that users install.

## Chat

`chat.rs`, in `src-tauri`, keeps the conversation, runs one request at a time and saves its result once. The page only shows it: `watch_chat` sends everything when a request starts or ends, and in between only the text and the activity, at most 20 times per second. So the page can load again in the middle of a request.

- `cancel_message` returns when the model is already as it was before. `would_lose_changes` tells whether a request is running, and the page asks before going on.
- Opening another project clears the conversation and the memory of the model.
- The file of the conversation has the requests with everything that was sent, the errors, the warnings and the tokens. The key is removed from each request when it ends, also if the user wrote it.
- If the connection dies without notice, the HTTP library finds out in about a minute, because it asks the other side every 15 seconds.

## Connections

`connections.rs`, in `src-tauri`, keeps the connections in `connections.json`, in the data folder of the app: name, address, model and the one in use. The keys go in the keychain of the system, through `keychain.rs`. See [decision 0006](decisions/0006-keychain-library.md).

- The page sends a key when the user writes it, and never gets it back. It only knows where it is: `none`, `keychain` or `session`.
- A key belongs to the server it was saved for. With another scheme, name or port, `prepare` leaves it out, and saving deletes it.
- Each key has its own random name in the keychain, and the file changes only after the key is there. So a failure in the middle never joins a key with the address of another.
- If the keychain does not take a key, it stays in the memory of the app and is never written.
- `provider.rs` has the commands. They work in another thread, because the keychain may ask the user for a password. There is a single question to a server at a time: a new one, `stop_asking` or closing the window stops the one before.
- A file that cannot be read is renamed to `connections.damaged.json`.

## Interface

- **Colors:** `tokens.css` defines the tokens of the design for each theme and maps them in Tailwind, as in `bg-panel`. Components never write raw colors.
- **Theme:** `useTheme` follows the system until the user picks one, and writes it in `data-theme`. The window starts hidden and the app calls `show_window` once it is drawn, so it never flashes the wrong theme.
- **Window:** it has no bar of the system. The header moves it through `data-tauri-drag-region`, and `src/window/` has its buttons. Tauri resizes it from the edges. If the page is not ready after 3 seconds, `window.rs` shows the window with the bar of the system, so it can be closed. `tauri.macos.conf.json` keeps the native buttons on macOS; it replaces the whole window entry, so a change of size goes in both files.
- **Inspector:** `src/inspector/` has the right panel. `useMaterialPreview` keeps the material that the user is trying apart from the model, so a drag shows at once and sends one `set_material` at the end. The viewer gets it apart from the parts too, so the shadows are not drawn again. `useTransformPreview` does the same for moves, turns and scales, and moves the whole group. `DraftField` keeps what is typed until it is confirmed.
- **Security:** the content security policy in `tauri.conf.json` lets the page load only the files of the app and talk only to Rust. Anything else has to be added there, and a blocked file gives no error on screen. Vite does not write small files inside the CSS, because the policy would block them. It does not apply in development, where the page comes from Vite.
- **Texts:** `useI18n` gives `t("theme.light")`. To add a text, write it in `en.json` and `es.json`. TypeScript rejects unknown keys, and a test fails if one is missing in a language.
- **Preferences:** `preferences.ts` keeps them in the local storage of the app, not in the project.

## Project file, version 1

A `.meshaix` file is a ZIP with two texts. `save_project` and `read_project` are the only ways in and out.

| File | Content |
|---|---|
| `project.json` | `version`, and for each part its `id`, `name`, `alias`, `visible`, `material` and `transform` |
| `model.json` | For each part, in the same order, its `id`, its `shape` or the `same_as` of a copy, `mirror` and `place` |

- `saved.rs`, in `meshaix-scene`, turns a model into a `SavedModel` and back. Only what cannot be calculated is stored. `transform` is the `Adjustment` of the part. References are always IDs, and `place` is always written with `to`.
- Numbers must come back bit by bit, so `serde_json` uses `float_roundtrip`.
- `format.rs` reads the version before anything else, because a newer file may have other fields. An unknown field or file is an error: ignoring it would lose it when saving. That is why anything new needs another version.
- `archive.rs` packs and unpacks in memory, with a limit on the unpacked size. The ZIP has checksums, so a damaged file is noticed.
- `replace.rs` writes a temporary file in the same folder, waits until it is on the disk and renames it over the old one. If the app is killed in the middle, a `.meshaix-*.tmp` file may stay in the folder. Opening or saving a project there deletes the ones that are over an hour old, because a newer one may belong to another window.
- `Scene::from_saved` checks everything as in a request, and also circles, sizes and limits. It returns another `Scene`, so an error cannot change the open one. It has no time limit, not even for each part, because the computer may be slower than the one that made the project. The user can cancel instead.
- `tests/fixtures/version-1.meshaix` must open in every later version. Add one for each new version.

## Saving and recovering

- `Session`, in `meshaix-project`, knows the open project: its file, its draft and the model that is already safe. It decides what to write, and `Status` tells the interface.
- `keeper.rs` runs the session in its own thread, so a slow disk never stops the interface. Every answer of the queue that changes the model goes there, and only the last of several in a row is written.
- **Drafts:** each one is a folder in `drafts/`, inside the data folder of the app. Its lock file is held while the app runs and the system frees it if the app dies, so a free lock means a draft to recover. Two open apps do not take the drafts of each other. The newest one is offered first. One that does not open is set aside until the app starts again, so it never hides the others, and only the user deletes it.
- **Changes from outside:** a `Stamp` identifies the content that the app last read or wrote. It is compared with the one on the disk before replacing the file, and before closing or opening another project. Only `replaces` skips that, when the user asks for it.
- **Limits:** `limits.rs`, in `meshaix-scene`, checks the whole model on every change. Its limits are below the ones of the file, so an open model can always be saved.
- **Dialogs:** Rust opens the file dialogs. The page cannot name a path, only ask for the file that was picked or a recent one.
- **Opening another project:** the queue counts the requests that arrive, and `would_lose_changes` gives that count as a `Checkpoint`. Opening sends it back. If another request arrived in between, the queue refuses with `model_changed` and cancels nothing, and the page asks again. The file is picked before asking, because the file dialog of Linux does not block the window.
- **While it opens:** `start_opening` gives an `Opening` before the file is read, so it can be cancelled from then on. Rust sends how many shapes are built, a few times per second. `useScene` keeps it in `opening`, and `OpeningNotice` shows it after 0.4 s. The model on screen stays but cannot be edited, because its changes would be lost when the other one appears.
- **Closing:** `check_before_closing` stops the window from closing, cancels what is opening, waits for the changes and closes it if nothing would be lost. If not, it sends `close-blocked` and the page asks. Before the page is ready the window just closes, and the draft stays.
- `useProject` runs one action at a time, because each one may wait for the user.
- **Tests:** the commands of `src-tauri` only take the state out of Tauri. What they do is in functions without a window, such as `show` and `settle`, and `tests.rs` calls them with a real queue, keeper and folder.

## When the app fails

`crash.rs`, in `src-tauri`, leaves a text file in `crashes/`, inside the data folder of the app. On Linux that is `~/.local/share/com.francodelport.meshaix/crashes`.

- The file is created when the app starts and deleted when it closes well, so it stays after any other ending. At first it says that the cause is unknown, because a library that fails, or the system stopping the app, gives no time to write. In that case, look for the cause in the records of the system, such as `coredumpctl` on Linux. A power cut or `kill -9` may leave one too.
- A failure of our code replaces that text with the message, the place in the code, the thread and the calls. The message is written only if it is a fixed text of the code. One that was built with data is left out, because it could have a key or a name of the project.
- The installed app has no names of functions, so its calls say `<unknown>`. The place is always there.
- Only the 10 newest files stay, and the ones of the apps that are open.
- The end of the session is not a failure, and leaves no file. See below.
- It does not cover the process of the page, which can fail without closing the app.

## When the session ends

`ending.rs`, in `src-tauri`, closes the app in order: it waits up to 3 seconds for the changes that were asked, writes them and deletes the crash record. Nobody can answer a question by then, so what is not in a file stays in its draft, and the app offers it the next time. The work of the agent that did not end is left out.

- **Windows and macOS** tell the window library, which ends the app with `RunEvent::Exit`, as when the window closes.
- **Linux** sends a signal, and may also take the display away first. `SIGTERM`, `SIGHUP` and `SIGINT` close the app. Without a display, GTK writes a message and ends the app at once, so `follow_display` listens to that message. If GTK changes its words, only a crash record with an unknown cause is left.

## While the agent works

`useScene` gives `isAgentWorking`, and `Editor` puts it in `EditingContext`. Each control asks `useCanEdit`, instead of blocking whole panels with `inert`, because selecting, scrolling and reading the values still work.

- When the agent starts, the previews are cancelled, the handles are removed, which cancels their drag, and the fields forget what was typed.
- The engine is the one that decides. A change that arrives between the start and the moment when the page knows it is refused with `agent_working`, and the page drops it without an error.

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
