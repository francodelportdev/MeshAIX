# MeshAIX

[Español](README.es.md)

A desktop app to create 3D models for video games by talking to an AI agent. It has its own geometry engine, written in Rust, and runs on Linux, Windows and macOS.

![The editor with a treasure chest made of ten parts](docs/screenshot.png)

**It is still in development, and the agent is not ready yet.** For now you can open the examples, change their parts by hand, save and open projects, and connect a model for when it arrives. [SPEC.md](SPEC.md), in Spanish, has the plan.

## Installation

There are no installers yet, so you have to build it. You need:

- [Rust](https://rustup.rs) 1.98 and [Bun](https://bun.sh) 1.4.
- The [system libraries of Tauri](https://v2.tauri.app/start/prerequisites/).

```bash
bun install
bun run tauri build --no-bundle
./target/release/meshaix
```

To work on the code, `bun run tauri dev` opens the app and updates it with each change.

## First model

1. Open the menu next to the name of the project, and pick an example.
2. Click a part, in the view or in the list.
3. Drag its arrows to move it, or change its color and size in the panel on the right.
4. Save the project with Ctrl+S. From then on, each change is saved by itself.

## Documentation

- [Architecture](docs/architecture.md): the modules and the file formats.
- [Providers](docs/providers.md): how to connect a model, and how to measure it.
- [Design](docs/design/README.md): how the interface looks and behaves.
- [Decisions](docs/decisions): what was chosen, and why.
