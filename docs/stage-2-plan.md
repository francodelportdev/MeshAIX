# Stage 2 plan

The agent goes before stage 1c, to measure as soon as possible how well a model builds. The order was 2, 1c, 2b and 3. The owner approved this plan on 2027-01-01. After the first conversations with a real model, [stage 1c](stage-1c-plan.md) goes before tasks 7 to 10, because the shapes limit the look of the models. Each task goes in its own branch and is confirmed before the next.

| # | Branch | What | Status |
|---|---|---|---|
| 1 | `feat/agent-quality-command` | A terminal command that sends the fixed requests to a model, and saves what it builds | Done |
| 2 | `feat/agent-undo-step` | A request is one step to undo. Cancelling goes back to the exact point and keeps what could be redone. Rust refuses the changes of the user meanwhile | Done |
| 3 | `feat/model-updates` | The changes that start in Rust reach the page once and in order. The selection goes with the message | Done |
| 4 | `feat/read-only-while-working` | Nothing in the interface changes the model while the agent works | Done |
| 5 | `feat/connect-model` | The window to connect a model, with the key in the keychain and a test of the connection | Done |
| 6 | `feat/chat` | The chat, as described below | Done |
| 6b | `feat/better-guide` | The guide asks for finished objects, with what the first real conversations got wrong. `set_parts` takes the materials | Done |
| 6c | `feat/guide-and-reasoning` | What the second conversations got wrong, arguments that are almost right, and how much the model thinks | Done |
| 7 | `feat/live-parts` | Each part shows as soon as its recipe is complete | |
| 8 | `feat/render-preview` | The agent sees the model from 4 sides, if it accepts images. The test of the connection finds out if it does, and the note of what is sent mentions the pictures | |
| 9 | `feat/history-memory-limit` | The history keeps up to 256 MB, and always the last step | |
| 10 | `docs/stage-2-results` | The quality with two providers, and the rest of `providers.md` | |

The order changed after the first task, so the owner can measure the quality from the app instead of the terminal. Nothing temporary is added for that.

## Chat

- The answer as it arrives, the progress, the warnings and Cancel.
- With an empty project, it shows some of the 10 fixed requests as ideas to click and send.
- A button saves the conversation in a file, with its errors, warnings and tokens and without the key, to show what failed.
- The ideas are in the language of the app, with the same texts as the command.
- If the user opens another project, makes a new one or closes the window while the agent works, the app asks whether to cancel the request, instead of only refusing.
- The same token limit as the command, and what the request spent in view.

## Decisions

- The first provider is DeepSeek. The second one is chosen after seeing its results.
- The app and the command share the code of the agent, in `crates/meshaix-agent`.
- The tools are a closed list: `get_scene`, `set_parts`, `delete_part`, `set_material` and `transform_part`, and `render_preview` from task 8.
- A part shown live is provisional. It enters the model only when the whole `set_parts` is valid.
- The project is saved once, at the end of a request.
- While the agent works, opening another project is refused too. The app asks first whether to cancel the request.
- While the agent works, everything that changes the model is blocked, and a notice says why. Selecting and moving the camera still work.
- What the user is dragging or typing when the agent starts is dropped, as with Escape. What was confirmed before stays, and goes before the work of the agent.
- Until stage 2b, a model without tools does not work, and the window to connect shows only servers compatible with OpenAI and local models.
- Three failures in a row of `set_parts` end a request.
- The warnings of the engine are one plain line under the answer of the agent.
- The model remembers the earlier requests as a short list with what was asked, answered and changed, and not as the whole conversation. Sending every recipe again would spend most of the limit, and DeepSeek refuses old answers without their reasoning. The current state of the model always goes whole.
- The conversation is not saved in the project, only in a file if the user asks, and is cleared when another one opens.
- Without a keychain, the key is kept only until the app closes, and the app says so.

## Quality

"Without errors" means that the request ends, the model has parts and none of them floats. The errors that the agent fixes are counted apart. That does not say whether the model looks like what was asked, so a person also gives each one a score from 1 to 5.

The requests are in `SPEC.md` section 12, in Spanish and in English, and do not change. The results say which language was used. The 3 changes to an example are reported apart. The examples of the instructions cannot look like any of them, and a test checks it.
