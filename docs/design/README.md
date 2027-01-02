# MeshAIX interface design

Reference for the app interface. `SPEC.md` defines what the app does; this file defines how it looks and behaves on screen. If they disagree, stop and ask.

Reference images: `editor-dark.png`, `editor-light.png`, `connect-model.png`.

If the images differ from this text, the text wins.

The images come from a prototype. Its chat replies, test result, boat and sample textures are placeholders: do not ship them.

## Principles

- The user does not know 3D modeling. Use plain words and show what each end of a control does.
- The model is the focus. Panels stay neutral; the accent marks selection and main actions only.
- Advanced options exist but start collapsed.

## Color tokens

Define them once as CSS variables, map them in Tailwind, and never write raw colors in components.

| Token | Use | Dark | Light |
|---|---|---|---|
| `--bg` | Window, input fields | `#14191C` | `#EDF1F2` |
| `--panel` | Header, side panels, chat | `#1C2327` | `#FCFDFD` |
| `--raised` | Segmented control track, option cards | `#283136` | `#E6ECEE` |
| `--line` | Borders and dividers | `#3A454B` | `#CDD7DA` |
| `--text` | Main text | `#E9EEF0` | `#162024` |
| `--muted` | Secondary text | `#A6B3BA` | `#52626A` |
| `--accent` | Main buttons, sliders, links | `#4FD1C5` | `#0B736D` |
| `--on-accent` | Text on accent | `#06211F` | `#FFFFFF` |
| `--accent-soft` | Selected row, help text, suggestion | `#1D3A3A` | `#D9EEEC` |
| `--danger` | Delete part | `#FF9A90` | `#B3261E` |
| `--viewport` | 3D background | `#11272D` | `#D3E0E4` |
| `--grid` | 3D floor grid | `#24434A` | `#B4C7CD` |
| `--selection` | Edges of the selected part | `#7DF0E5` | `#00655F` |
| `--axis-x` | X label | `#FF9A90` | `#B3261E` |
| `--axis-y` | Y label | `#86D991` | `#1B6E2C` |
| `--axis-z` | Z label | `#8DBBFF` | `#1F56B5` |

### Theme

- First launch follows the system theme. After the user picks one, remember it.
- Set the theme before first paint, so the window never flashes the wrong one.
- The 3D view reads the same tokens and updates without reloading the model.

## Type

- Interface: Hanken Grotesk 400, 500, 600, 700. Fallback `system-ui`.
- IDs, aliases and numbers: DM Mono 400, 500. Fallback `monospace`.
- Bundle both fonts with the app and include their licenses. It must work offline.

| Use | Size | Weight |
|---|---|---|
| Dialog title | 24px | 700 |
| Part name | 18px | 700 |
| App name | 17px | 700 |
| Chat input | 16px | 400 |
| Body, labels, section titles | 14px | 400 / 600 |
| Aliases, values, notes | 13px | 400 |
| Slider ends, IDs | 12px | 400 |

## Layout

Reference window 1280×800. Minimum 680×700, so it fits in half a screen.

| Area | Size |
|---|---|
| Header | 56px high |
| Left panel | 232px wide, own scroll |
| Inspector | 316px wide, own scroll |
| Viewport | Remaining space |
| Chat | Below the viewport, input 48px. Message log 72px high while there is little to read, and 180px with ideas or messages |

- Under 1024px wide, the inspector goes below the left panel, in one 316px column, and the theme switch shows only its icons.
- The chat never covers the model: the viewport keeps at least 200px of height.
- Buttons and inputs: 40 to 48px high. Icon buttons: 44×44px.
- Radius: 8px controls, 10px chat input and option cards, 12px menus, 16px dialogs.
- Panel side padding: 16px. Gap between related controls: 6 to 8px.
- Shadows only on menus and dialogs.
- Icons: 2px stroke, `currentColor`, one single set. No emoji.

## Header

Logo, app name, project name with its menu, undo, redo, then on the right: connected model, theme switch, Export.

- The header replaces the title bar of the system. Dragging its empty areas moves the window, and a double click maximizes or restores it.
- At the far right, after everything else: minimize, maximize or restore, and close. 44×44px icon buttons in `--muted`; the icon of close turns `--danger` on hover.
- On macOS, the native buttons stay at the left and the header leaves room for them.
- When not maximized, the window has a 1px `--line` border, because the system draws none.
- The project menu has Examples, New, Open, Open recent, Save, Save as and the language. Open recent unfolds the last 5 projects in the same menu, and is hidden while there are none.
- Next to the name, in 13px `--muted`: "Not saved" while there is no file, "Saving…" or "Saved". Nothing for an example or a new project without changes. If saving fails, "Could not save" in `--danger`, which is a button that shows the notice again.
- The notice of a failed save goes over the viewport. It says why, that the changes are still open, and offers Save as and either trying again or replacing the file. It can be closed.
- If opening a project takes more than 0.4 s, a notice over the viewport says "Opening…", with its percentage, a bar and Cancel. Meanwhile the open model stays in view and cannot be changed, but the header works: closing the window cancels the opening.
- While the agent works, a notice at the bottom of the viewport says so, and that the user can edit when it finishes. It has a spinner and no buttons, and does not cover the ones of the camera. What changes the model is disabled, not hidden, except the handles and their buttons. The language is disabled too, because the names of an example change with it.
- What is being dragged or typed when the agent starts is dropped, as with Escape: the part, the slider or the field goes back to the value of the model. A change that was confirmed before stays.
- The right button shows no menu, except in a text field, to copy and paste.
- Dialogs appear only when something would be lost, or to recover work after a crash. The main button is the safe one, and Escape changes nothing. Shortcuts do not work behind a dialog.
- Save and Open work from the keyboard while typing in a field too. They confirm the field first, and the focus stays in it. A wrong text stays with its problem below, and the rest is saved.
- Undo and redo are disabled, not hidden, when there is nothing to do.
- Export opens a menu: GLB "For games, with textures", OBJ "Works almost everywhere", STL "Shape only, no textures".
- Hidden parts are not exported by default. When there are any, the menu says how many and offers "Include hidden parts".

## Left panel

Parts on top, Library below.

- **Parts:** one 40px row per part, with a swatch and its name. The selected row uses `--accent-soft` and weight 600. Hidden parts say so in the row.
  - Each row ends with an eye button that hides or shows its part. A hidden part has a crossed eye, the word "Hidden" and its name in `--muted`.
  - Selecting a row selects the part in the viewport, and the other way around. The list scrolls to the selected row when it is out of view.
  - A double click frames the part without turning the view.
  - Tab stops once in the list, at the selected row and its eye. The up and down arrows, Home and End move the selection, and Enter frames the part.
  - Long names are cut with an ellipsis, and the tooltip has the whole name.
- **Library:** two tabs, Textures and Meshes. The Meshes tab appears in stage 4. "Import" sits next to the title and is the same button for both.
- **Textures tab:** two-column grid with thumbnail and alias. Clicking one adds its alias to the chat input. Dragging one onto a part in the viewport applies it. One alias groups all the maps of a texture, and they are applied together; "Advanced textures" changes a single map.

## Viewport

- Drag orbits, drag with the right button pans, the wheel zooms toward the pointer, click selects. A drag under 5px counts as a click.
- "Fit view" keeps the direction the user is looking from.
- Opening a model and "Fit view" frame it whole, whatever its size, with a margin and clear of the panels. Editing a part does not move the camera. What the agent builds in an empty project stays framed, until the user moves the view.
- The selected part shows its outline and its sharp edges in `--selection`, not every line of the mesh. Do not tint its surface: the user is judging its color.
- While a texture is dragged over the viewport, the part under the pointer is highlighted before dropping.
- Top left: part and triangle count. Top right: zoom in, zoom out, fit view, auto-rotate.
- Auto-rotate starts off. Its button turns it on and stops it, and shows its state.
- The selected part shows handles to move, rotate and scale it, with X, Y and Z in `--axis-x`, `--axis-y` and `--axis-z`. Scale has a single handle, because it is uniform.
- Handles run the same commands as the inspector: changes show while dragging, and one drag is one undo step. Escape cancels it halfway.
  - One mode at a time: move, rotate or scale, with three buttons under the part count and the keys W, E and R. The buttons show only while a visible part is selected.
  - Handles keep their size on screen and show through the model, with a border in `--panel`. They can be grabbed up to 10px away, and the center stays free to click the part.
  - Move and scale handles go in the center of the part. Rings go where the part turns, and each one changes a single number of the inspector.
  - An arrow that points at the camera hides, because it could not be dragged with precision.
  - While dragging, the value reads next to the pointer: `+0.25 m`, `+15°`, or the final scale, `150 %`. The other axes fade, and the auto-rotation waits.
  - Holding Ctrl, or Cmd on macOS, moves in steps of 5 cm and turns in steps of 15°, both from where the part was. The scale goes to multiples of 10%.
- Environment light, reflections and soft shadows. The light is neutral, like a photo studio, and the same in both themes: the theme changes the background, not the color of the model.
- Flat metals show a gradient that changes while the view turns.
- The floor grid fades with the distance and at low angles, without an edge at the horizon. Seen from below, it never crosses in front of the model. An empty project shows it too.
- Moving, rotating or scaling a part also moves the parts placed on it, as one group.
- Render on demand, not in a constant loop, except while auto-rotate is on.

## Inspector

Always describes the selected part. With nothing selected, show one line explaining how to select.

**Top:** texture swatch, editable name, hide button, help button `?`, and the ID below.

- The name is the only text the user edits. The alias is generated from it and changes with it; the ID never changes.
- Hiding a part is saved in the project and is one undo step.
- Enter or leaving the field confirms the name, as one undo step. Escape gives back the old one.
- A name without letters or numbers is explained under the field, and what was typed stays. A repeated name is allowed, with a note under the field.

**Sections,** each one collapsible. Remember which are open.

| Section | Starts | Contents |
|---|---|---|
| Material | Open | Texture, color, finish, roughness, metal, texture repeat, texture rotation |
| Size and position | Open | Position (meters), rotation (degrees), scale, "Place on floor" button, reset button |
| Advanced textures | Closed | Relief (normal), roughness and metal maps |
| Geometry | Closed | Length × width × height, triangles |

**Bottom:** Delete part, in `--danger`. No confirmation, because undo restores it. The next part in the list is selected, or the last one if there is no next.

### Finish presets

| Preset | Metallic | Roughness |
|---|---|---|
| Matte | 0 | 0.90 |
| Satin | 0 | 0.50 |
| Polished | 0 | 0.15 |
| Metal | 0.90 | 0.30 |

A preset is marked only when both values match. Moving a slider clears the mark.

### Slider ends

| Slider | Range | Left | Right |
|---|---|---|---|
| Roughness | 0–100% | Shiny | Dull |
| Metal | 0–100% | None | Pure metal |
| Texture repeat | 0.25–12x, logarithmic, with a mark at 1x | Large pattern | Small pattern |
| Texture rotation | 0–360° | | |
| Scale | 50–200% | | |

- Scale is uniform and goes from 1 to 10000%. A number field next to the slider takes any value in that range. Outside 50–200%, the slider stays at its end and the field shows the real value.
- Texture repeat at 1x is the real size: each texture states how many meters it covers.
- Position is where the part ends up in the model. Rotation and scale are its own, without those of the part it is placed on.
- Scaling keeps one point still: the center of the base for a whole group, or the contact point for a part placed on another. A table leg grows downward and does not go through the top.
- "Place on floor" moves the whole group up or down until its lowest point touches the floor, as one undo step. It is disabled when the group already touches it.
- Numbers are shown rounded: 3 decimals for meters and 1 for degrees and percent, with the decimal sign of the language. The exact value stays until the user changes that field, and changing one axis does not touch the others.
- Number fields take a comma or a point. Enter or leaving the field confirms, Escape cancels, and the up and down arrows add or take 0.01 m, 1° or 1%. A wrong text stays, with the problem below.
- A part placed on another says so, such as "Follows: Body". Clicking the name selects that part.
- Length, width and height are those of the part with its scale. Turning it does not change them.
- The reset button is disabled when nothing was moved, turned or scaled by hand.
- Color multiplies the texture. White leaves it unchanged.
- Changes show while dragging. One drag is one undo step, and so is holding an arrow key on a control.
- The color has a field for its code, and a button that opens a picker with its strength, brightness and hue.
- While the agent works, the inspector is read-only, like everything that changes the model (`SPEC.md` section 6). Its values, its sections, the help and the link to another part still work.

### Help text

The `?` button shows one short note per open section. The choice is remembered.

- Material: "What the part looks like it is made of. Pick a texture; the finish sets how it reflects light." Until textures arrive in stage 3, it does not mention them.
- Size and position: "X is length, Y is width and Z is up. Measurements are in meters and turns in degrees."
- Advanced textures: "Optional. They add detail without adding triangles: relief fakes dents, and the other two mark which areas shine or are metal."
- Geometry: "Fewer triangles make the game run lighter."

## Chat

- Each message shows who wrote it: You or Agent. The log scrolls to the newest one.
- `@` opens the texture list above the input. Plain words that match a texture show a suggestion; it is never applied by itself.
- While the agent works, Send becomes Cancel.
- The upper edge of the chat changes the height of the log: by dragging it, or with the arrows, Home and End. A double click goes back to the usual one. It is remembered.
- Enter sends and Shift+Enter makes a line. The field grows with its text. After sending, while nothing else is written, `Ctrl+Z` undoes the request.
- Progress shows as one line in the log, in plain words: "Building: Hull".
- Tokens used appear in 12px `--muted` text below the reply, only when the provider reports them.
- Errors use plain words: what failed, what to do, which parts stayed in the model and a button to try again. The technical message sits under "Details", collapsed.
- Warnings of the engine are one line in 13px `--muted`, below the reply.
- If an answer was cut, the tokens say "More than", because the last ones are unknown.
- An empty project shows ideas that are sent with a click. Without a connection, Send becomes "Connect a model", and what was written stays.
- An icon at the top right of the log saves the conversation in a file.
- Opening another project or closing the window while the agent works asks whether to cancel the request. Letting it finish is the main button.

## Connect model dialog

Title "Connect your model". It opens from the header, with a button that has the name of the connection in use, or "Connect a model". Under 1024px it shows only its icon.

With saved connections, it starts with their list: one is picked, and each one can be edited or deleted. Deleting asks in the same row, because the key goes too. If the one in use is deleted, none is picked in its place. Without connections, it starts with the form.

Four options in a 2×2 grid: OpenAI-compatible API, Claude API, local model, Claude Code. The Claude ones arrive in stage 2b.

- API and local options ask for name, address, model and key. Templates fill in the address; an empty one takes any other service.
- "Show models" brings the list of the service, which is filtered while typing. The name can always be written by hand.
- "Reasoning" goes below the model, and only with a service that documents it. Its first option is the usual of the service, and a line says what less reasoning changes.
- The key field is masked and says it stays on this computer. A saved key is never shown: the form says where it is, and lets the user replace or delete it. If the address changes to another server, it asks for another key. Without a keychain, a notice says that the key lasts until the app closes. Local models do not require a key. Claude Code asks for nothing.
- A note says what is sent and to whom: messages, recipes, part and texture names, and previews if the model accepts images. It does not mention textures or previews until they exist. With a local model, it says that nothing leaves the computer, except for the cloud models of Ollama, which run on the internet.
- "Test connection" shows one of: works fully, works in basic mode, does not work, why and what to do. Before it, a line warns that it spends a few tokens. It can be stopped, and changing a field drops its result.
- Save is the main button, and Enter does the same. The buttons stay in view while the form scrolls.
- `Esc` and Close dismiss it. Focus stays inside while open and returns to the button that opened it.

## Accessibility

- Everything works with the keyboard, with a visible 2px `--accent` focus ring.
- Icon buttons have a label. Toggles expose their state.
- Never rely on color alone: axes keep their letter, selection keeps its weight.
- Respect the system's reduced motion setting.

## Language

English and neutral Spanish. The first launch follows the system language, or uses English if it is neither. The user changes it from the project menu, without restarting, and it is remembered. All text comes from translation files. In Spanish, numbers use a decimal comma, and fields accept both signs. Leave room: Spanish runs longer.

## What to build in each stage

| Stage | From this design |
|---|---|
| 1b | Themes, layout, header as the window bar, undo and redo, parts list, viewport with its buttons, handles, lights and shadows, inspector without textures |
| 2 | Chat with progress, tokens and errors, Cancel, connect model dialog |
| 2b | Claude API and Claude Code options |
| 3 | Library with the Textures tab, importing textures, dragging them onto parts, texture controls, advanced textures, `@` and suggestions |
| 4 | Meshes tab, importing meshes, Export with the hidden parts notice |

Do not show controls that do nothing yet: add each one in its stage.
