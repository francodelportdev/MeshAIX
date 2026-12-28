# MeshAIX interface design

Reference for the app interface. `SPEC.md` defines what the app does; this file defines how it looks and behaves on screen. If they disagree, stop and ask.

Reference images: `editor-dark.png`, `editor-light.png`, `connect-model.png`.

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

Reference window 1280×800. Minimum 1024×700.

| Area | Size |
|---|---|
| Header | 56px high |
| Left panel | 232px wide, own scroll |
| Inspector | 316px wide, own scroll |
| Viewport | Remaining space |
| Chat | Below the viewport, message log 72px high, input 48px |

- Buttons and inputs: 40 to 48px high. Icon buttons: 44×44px.
- Radius: 8px controls, 10px chat input and option cards, 12px menus, 16px dialogs.
- Panel side padding: 16px. Gap between related controls: 6 to 8px.
- Shadows only on menus and dialogs.
- Icons: 2px stroke, `currentColor`, one single set. No emoji.

## Header

Logo, app name, project name, undo, redo, then on the right: connected model, theme switch, Export.

- Undo and redo are disabled, not hidden, when there is nothing to do.
- Export opens a menu: GLB "For games, with textures", OBJ "Works almost everywhere", STL "Shape only, no textures".

## Left panel

- **Parts:** one 40px row per part, with a swatch and its name. The selected row uses `--accent-soft` and weight 600. Hidden parts say so in the row.
- **Textures:** two-column grid with thumbnail and alias. Clicking one adds its alias to the chat input. "Import" sits next to the title.

## Viewport

- Drag orbits, wheel zooms, click selects. A drag under 5px counts as a click.
- The selected part shows its edges in `--selection`. Do not tint its surface: the user is judging its color.
- Top left: part and triangle count. Top right: zoom in, zoom out, fit view.
- Render on demand, not in a constant loop.

## Inspector

Always describes the selected part. With nothing selected, show one line explaining how to select.

**Top:** texture swatch, editable name, hide button, help button `?`, and the ID below.

**Sections,** each one collapsible. Remember which are open.

| Section | Starts | Contents |
|---|---|---|
| Material | Open | Texture, color, finish, roughness, metal, texture repeat |
| Size and position | Open | Position (meters), rotation (degrees), scale, reset button |
| Advanced textures | Closed | Relief (normal), roughness and metal maps |
| Geometry | Closed | Length × width × height, triangles |

**Bottom:** Delete part, in `--danger`. No confirmation, because undo restores it.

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
| Texture repeat | 1–12x | Large pattern | Small pattern |
| Scale | 50–200% | | |

- Color multiplies the texture. White leaves it unchanged.
- Changes show while dragging. One drag is one undo step.
- While the agent works, the inspector is read-only (`SPEC.md` section 6).

### Help text

The `?` button shows one short note per open section. The choice is remembered.

- Material: "What the part looks like it is made of. Pick a texture; the finish sets how it reflects light."
- Size and position: "X is length, Y is width and Z is up. Measurements are in meters and turns in degrees."
- Advanced textures: "Optional. They add detail without adding triangles: relief fakes dents, and the other two mark which areas shine or are metal."
- Geometry: "Fewer triangles make the game run lighter."

## Chat

- Each message shows who wrote it: You or Agent. The log scrolls to the newest one.
- `@` opens the texture list above the input. Plain words that match a texture show a suggestion; it is never applied by itself.
- While the agent works, Send becomes Cancel.

## Connect model dialog

Title "Connect your model". Four options in a 2×2 grid: OpenAI-compatible API, Claude API, local model, Claude Code.

- API options ask for address, model and key. The key field is masked and says it stays on this computer. Local models do not require a key. Claude Code asks for nothing.
- "Test connection" shows one of: works fully, works in basic mode, does not work and why.
- `Esc` and Close dismiss it. Focus stays inside while open and returns to the button that opened it.

## Accessibility

- Everything works with the keyboard, with a visible 2px `--accent` focus ring.
- Icon buttons have a label. Toggles expose their state.
- Never rely on color alone: axes keep their letter, selection keeps its weight.
- Respect the system's reduced motion setting.

## Language

English by default, Spanish available. All text comes from translation files. Leave room: Spanish runs longer.

## What to build in each stage

| Stage | From this design |
|---|---|
| 1b | Themes, layout, header with undo and redo, parts list, viewport, inspector without textures |
| 2 | Chat, Cancel, connect model dialog |
| 2b | Claude API and Claude Code options |
| 3 | Texture library, texture controls, advanced textures, `@` and suggestions |
| 4 | Import and Export |

Do not show controls that do nothing yet: add each one in its stage.
