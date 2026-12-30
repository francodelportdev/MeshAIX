/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import {
  loadUpdates,
  mergeParts,
  meshScale,
  textureRepeat,
  type PartSummary,
  type Pose,
} from "./scene";

const FIXTURE = new URL("../../crates/meshaix-geometry/tests/fixtures/cube.maix", import.meta.url);

function fetchCube(): Promise<ArrayBuffer> {
  return Promise.resolve(new Uint8Array(readFileSync(FIXTURE)).buffer);
}

const TOP: PartSummary = {
  part_id: "part_1",
  name: "Top",
  alias: "top",
  size: [1, 1, 1],
  bounds: { min: [-0.5, -0.5, 0.5], max: [0.5, 0.5, 1.5] },
  pose: { position: [0, 0, 1], rotation: [0, 0, 0], scale: 1 },
  mirror: [],
  mesh_id: 1,
  mesh_changed: true,
};
const LEG: PartSummary = { ...TOP, part_id: "part_2", name: "Leg", alias: "leg", mesh_id: 2 };

describe("scene parts", () => {
  it("asks only for the meshes that changed and keeps the others", async () => {
    const before = mergeParts([], await loadUpdates([TOP, LEG], [], fetchCube));
    const fetchMesh = vi.fn(fetchCube);
    const after = mergeParts(
      before,
      await loadUpdates([{ ...TOP, mesh_id: 3 }], before, fetchMesh),
    );

    expect(fetchMesh.mock.calls).toEqual([[3]]);
    expect(after.map((part) => part.id)).toEqual(["part_1", "part_2"]);
    expect(after[0].geometry).not.toBe(before[0].geometry);
    expect(after[1]).toBe(before[1]);
  });

  it("moves a part without asking for its mesh", async () => {
    const before = mergeParts([], await loadUpdates([TOP, LEG], [], fetchCube));
    const fetchMesh = vi.fn(fetchCube);
    const pose: Pose = { position: [2, 0, 0], rotation: [0, 0, 45], scale: 1.5 };
    const moved: PartSummary = { ...LEG, pose, mesh_changed: false };
    const after = mergeParts(before, await loadUpdates([moved], before, fetchMesh));

    expect(fetchMesh).not.toHaveBeenCalled();
    expect(after[1].pose).toEqual(pose);
    expect(after[1].geometry).toBe(before[1].geometry);
  });

  it("adds new parts at the end", async () => {
    const before = mergeParts([], await loadUpdates([TOP], [], fetchCube));
    const after = mergeParts(before, await loadUpdates([LEG], before, fetchCube));
    expect(after.map((part) => part.alias)).toEqual(["top", "leg"]);
  });

  it("asks once for the mesh of a part and its copies", async () => {
    const copy: PartSummary = { ...TOP, part_id: "part_3", alias: "copy", mirror: ["x"] };
    const fetchMesh = vi.fn(fetchCube);
    const updates = await loadUpdates([TOP, copy], [], fetchMesh);
    expect(updates.map((update) => update.isReused)).toEqual([false, true]);
    const parts = mergeParts([], updates);
    expect(fetchMesh).toHaveBeenCalledOnce();
    expect(parts[1].geometry).toBe(parts[0].geometry);

    const later = await loadUpdates([{ ...copy, part_id: "part_4" }], parts, fetchMesh);
    expect(fetchMesh).toHaveBeenCalledOnce();
    expect(later[0].geometry).toBe(parts[0].geometry);
  });

  it("keeps a part as it was when its mesh was already replaced", async () => {
    const before = mergeParts([], await loadUpdates([TOP], [], fetchCube));
    const fetchNothing = () => Promise.resolve(new ArrayBuffer(0));
    const updates = await loadUpdates([{ ...TOP, mesh_id: 3 }], before, fetchNothing);
    expect(mergeParts(before, updates)).toEqual(before);
  });

  it("reflects the texture as many times as the mesh", () => {
    expect(meshScale(2, ["x", "z"])).toEqual([-2, 2, -2]);
    expect(textureRepeat(2, ["x"])).toEqual([-2, 2]);
    expect(textureRepeat(2, ["x", "y"])).toEqual([2, 2]);
    expect(textureRepeat(2, ["y", "z"])).toEqual([-2, -2]);
  });
});
