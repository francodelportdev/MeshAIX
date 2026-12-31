# Agent rules

Rules for any agent working on this repository. They come from section 13 of [SPEC.md](SPEC.md), which also defines the product and its stages. If the two disagree, stop and ask the owner.

## Working in parts

- One stage at a time, split into small tasks. One branch and one pull request per task.
- Every task leaves the app working and the tests green.
- Do not add features, dependencies or abstractions the current task does not need.
- When a stage ends, stop, summarize what was done and wait for confirmation before the next one.

## Git

The main branch is `master`. The agent creates all other branches. The project owner makes the commits, pushes, pull requests and merges into `master`.

For every task, the agent:

1. Checks that there are no uncommitted changes and that the previous task is already in `master`. If not, stops and says so.
2. Creates the branch from `master`: `feat/part-selection`, `fix/glb-export`, `docs/providers`.
3. Makes the changes and runs formatting, linting and tests.
4. Leaves the changes uncommitted and stops. Delivers: what changed, how to test it and a suggested commit message, in English and using Conventional Commits (`feat: add part selection`).
5. Waits for the owner to confirm the merge before starting the next task.

The agent never runs `git commit`, `git push`, `git merge`, `git rebase`, `git reset --hard` or `gh pr`. It never discards changes it did not make.

If a task is better split into several commits, say which files go in each one. Keep `.gitignore` up to date and warn if a key, a `.env` or a personal file shows up among the changes.

## Interface

Every interface task follows [docs/design/README.md](docs/design/README.md) and its reference images. If it disagrees with `SPEC.md`, stop and ask the owner. Do not show controls that do nothing yet: add each one in its stage.

## Code

- Everything in English: names, comments, commits and technical documentation.
- Each function does one thing and its name says what. If a comment is needed to explain what it does, first improve the name or split it.
- Prefer early returns over nested conditions.
- Explicit types at module boundaries. No `any` in TypeScript and no Rust `unwrap()` outside tests.
- Errors are handled or returned with context; never silenced.
- No dead code, commented-out code or `TODO` without a linked issue.
- Automatic formatting and linting in CI: Prettier, ESLint, `rustfmt` and Clippy.

## Comments

- In English, one line, and only when the reason is not visible in the code.
- Explain why, not what.
- No decorative headers, separators or comments that repeat the code.

```ts
// Bad: loop through the parts and check if each one has a texture
// Good: STL has no units, so ask the user for the scale
```

## Documentation

Long explanations go in files, not in comments:

- `README.md`: what it is, screenshot, installation and first model. In English, with a Spanish version.
- `docs/architecture.md`: modules, data flow and where everything goes.
- `docs/providers.md`: how to connect a model and how to add an adapter.
- `docs/decisions/`: a short note per important decision, with the reason and what was ruled out.
- `CONTRIBUTING.md`: how to build, test and submit changes.
- Public API of each module: one line of documentation per exported function.

Documentation is updated in the same pull request that changes the behavior.

## Tests and verification

- Automated tests for: the agent loop with a mock provider, engine operations, the binary format, reference detection, undo, saving and opening, and GLB export.
- Check Claude Code options and the Manifold API against the installed version, and each provider API against its documentation. Not from memory.
- Never use the camera or the microphone, and never record the screen or the desktop.
- Visual checks capture only the MeshAIX window. If that is not possible, ask the owner for the capture.
