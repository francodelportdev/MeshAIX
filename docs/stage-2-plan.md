# Stage 2 plan

The agent goes before stage 1c, to measure as soon as possible how well a model builds. The order is 2, 1c, 2b and 3. The owner approved this plan on 2027-01-01. Each task goes in its own branch and is confirmed before the next.

| # | Branch | What | Status |
|---|---|---|---|
| 1 | `feat/agent-quality-command` | A terminal command that sends the fixed requests to a model, and saves what it builds | In review |
| 2 | `feat/agent-undo-step` | A request is one step to undo. Cancelling goes back to the exact point and keeps what could be redone. Rust refuses the changes of the user meanwhile | |
| 3 | `feat/history-memory-limit` | The history keeps up to 256 MB, and always the last step | |
| 4 | `feat/model-updates` | The changes that start in Rust reach the page once and in order. The selection goes with the message | |
| 5 | `feat/render-preview` | The agent sees the model from 4 sides, if it accepts images | |
| 6 | `feat/read-only-while-working` | Nothing in the interface changes the model while the agent works | |
| 7 | `feat/connect-model` | The window to connect a model, with the key in the keychain and a test of the connection | |
| 8 | `feat/chat` | The chat, with the answer as it arrives, the progress, the tokens, the warnings and Cancel | |
| 9 | `feat/live-parts` | Each part shows as soon as its recipe is complete | |
| 10 | `docs/stage-2-results` | The quality with two providers, and the rest of `providers.md` | |

## Decisions

- The first provider is DeepSeek. The second one is chosen after seeing its results.
- The app and the command share the code of the agent, in `crates/meshaix-agent`.
- The tools are a closed list: `get_scene`, `set_parts`, `delete_part`, `set_material` and `transform_part`, and `render_preview` from task 5.
- A part shown live is provisional. It enters the model only when the whole `set_parts` is valid.
- The project is saved once, at the end of a request.
- While the agent works, everything that changes the model is blocked. Selecting and moving the camera still work.
- Until stage 2b, a model without tools does not work, and the window to connect shows only servers compatible with OpenAI and local models.
- Three failures in a row of `set_parts` end a request.
- The warnings of the engine are one plain line under the answer of the agent.
- The conversation is not saved in the project, and is cleared when another one opens.
- Without a keychain, the key is kept only until the app closes, and the app says so.

## Quality

"Without errors" means that the request ends, the model has parts and none of them floats. The errors that the agent fixes are counted apart. That does not say whether the model looks like what was asked, so a person also gives each one a score from 1 to 5.

The requests are in `SPEC.md` section 12 and do not change. The 3 changes to an example are reported apart. The examples of the instructions cannot look like any of them, and a test checks it.
