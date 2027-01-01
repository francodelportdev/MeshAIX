# 0004: Keep each project in a single file

Date: 2026-12-31

## Decision

A project is one `.meshaix` file: a ZIP with `project.json`, `model.json` and, later, its textures and meshes. It was going to be a folder, with a single file as an idea for later.

## Reasons

- Users copy, send and back up one file, like any document. A folder can lose a piece on the way.
- Replacing a file is one step for the disk. With a folder, a power cut could leave two texts from different saves, so it needed save numbers and a previous version.
- Everybody can look inside with any ZIP program.

## Cost

Saving writes the whole file again, also when only a color changed. Today a project takes a few KB. With textures it may take tens of MB, so measure the automatic save in stage 3. Images are already compressed and can be stored as they are.

## Library

`zip` 9.10, with only deflate and without dates. It is written in Rust, compares the checksums and detects repeated names, overlapping files and headers that contradict each other.

## Ruled out

- **A folder:** see the reasons above.
- **A single JSON:** images would have to be written as text, which takes a third more space.
- **Our own ZIP code:** not tried. Reading files from other people is where mistakes cost the most.
