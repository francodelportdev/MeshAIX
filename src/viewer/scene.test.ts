/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { loadUpdates, mergeParts, type PartSummary, type Pose } from "./scene";

const FIXTURE = new URL("../../crates/meshaix-geometry/tests/fixtures/cube.maix", import.meta.url);

function fetchCube(): Promise<ArrayBuffer> {
  return Promise.resolve(new Uint8Array(readFileSync(FIXTURE)).buffer);
}

const TOP: PartSummary = {
  part_id: "part_1",
  alias: "top",
  size: [1, 1, 1],
  bounds: { min: [-0.5, -0.5, 0.5], max: [0.5, 0.5, 1.5] },
  pose: { position: [0, 0, 1], rotation: [0, 0, 0], scale: 1 },
  mesh_changed: true,
};
const LEG: PartSummary = { ...TOP, part_id: "part_2", alias: "leg" };

describe("scene parts", () => {
  it("asks only for the meshes that changed and keeps the others", async () => {
    const before = mergeParts([], await loadUpdates([TOP, LEG], fetchCube));
    const fetchMesh = vi.fn(fetchCube);
    const after = mergeParts(before, await loadUpdates([TOP], fetchMesh));

    expect(fetchMesh.mock.calls).toEqual([["part_1"]]);
    expect(after.map((part) => part.id)).toEqual(["part_1", "part_2"]);
    expect(after[0].geometry).not.toBe(before[0].geometry);
    expect(after[1]).toBe(before[1]);
  });

  it("moves a part without asking for its mesh", async () => {
    const before = mergeParts([], await loadUpdates([TOP, LEG], fetchCube));
    const fetchMesh = vi.fn(fetchCube);
    const pose: Pose = { position: [2, 0, 0], rotation: [0, 0, 45], scale: 1.5 };
    const moved: PartSummary = { ...LEG, pose, mesh_changed: false };
    const after = mergeParts(before, await loadUpdates([moved], fetchMesh));

    expect(fetchMesh).not.toHaveBeenCalled();
    expect(after[1].pose).toEqual(pose);
    expect(after[1].geometry).toBe(before[1].geometry);
  });

  it("adds new parts at the end", async () => {
    const before = mergeParts([], await loadUpdates([TOP], fetchCube));
    const after = mergeParts(before, await loadUpdates([LEG], fetchCube));
    expect(after.map((part) => part.alias)).toEqual(["top", "leg"]);
  });
});
