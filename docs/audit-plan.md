# Audit plan

An audit on 2027-01-01 found no critical problems, and five important ones. The owner approved these fixes, in this order. Each one goes in its own branch and is confirmed before the next.

| # | Branch | Status |
|---|---|---|
| 1 | `fix/project-safety` | In review |
| 2 | `fix/long-operations` | Pending |
| 3 | `fix/app-hardening` | Pending |
| 4 | `fix/test-gaps` | Pending |
| 5 | `chore/finish-stage-1b` | Pending |

## 1. Project safety

- The file is picked before asking about the changes, and Rust refuses to open another project if there are new ones.
- Closing compares the content of the file with what the app last read or wrote.
- A draft that cannot be read does not hide the others.

## 2. Long operations

- The groups of parts are calculated only once. The checks respect their time limit and Cancel.
- Opening a project shows "Opening…" with its progress and a Cancel button. Closing the window cancels it.
- There is no limit on the total time to open: a saved project must always open.
- Selecting a part of 50,000 triangles does not freeze the interface.

## 3. App hardening

- Remove the `opener` plugin, which nothing uses.
- Define the content security policy, and test it in the app built for release.
- Run `cargo audit` again.

## 4. Test gaps

- Fix "does not rename the parts of an example that was edited", which passes without testing anything.
- Add the missing tests of the interface: the order of the answers, freeing geometries and cancelling a model that is opening.
- Add the missing tests of `src-tauri`, and one that cancels in the middle of opening.
- Check each one by removing what it covers: it must fail.

## 5. End of stage 1b

- The known pending work: remove what is temporary, the grid seen from below, the resolution while the view turns by itself, Ctrl+A, the `.tmp` files and the empty project.
- The code that nothing uses, and what is left of the template.

## Left for later

| Stage | What |
|---|---|
| 1c | Split `build_geometry` |
| 2 | A memory limit for the history, one step to undo for each request of the agent, and showing the warnings of the engine |
| 5 | `LICENSE` and the notices of the other libraries |
