/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { loadParts, mergeParts } from "./scene";

const FIXTURE = new URL("../../crates/meshaix-geometry/tests/fixtures/cube.maix", import.meta.url);

function fetchCube(): Promise<ArrayBuffer> {
  return Promise.resolve(new Uint8Array(readFileSync(FIXTURE)).buffer);
}

const TOP = { part_id: "part_1", alias: "top" };
const LEG = { part_id: "part_2", alias: "leg" };

describe("scene parts", () => {
  it("asks only for the parts that changed and keeps the others", async () => {
    const before = await loadParts([TOP, LEG], fetchCube);
    const fetchMesh = vi.fn(fetchCube);
    const after = mergeParts(before, await loadParts([TOP], fetchMesh));

    expect(fetchMesh.mock.calls).toEqual([["part_1"]]);
    expect(after.map((part) => part.id)).toEqual(["part_1", "part_2"]);
    expect(after[0].geometry).not.toBe(before[0].geometry);
    expect(after[1]).toBe(before[1]);
  });

  it("adds new parts at the end", async () => {
    const before = await loadParts([TOP], fetchCube);
    const after = mergeParts(before, await loadParts([LEG], fetchCube));
    expect(after.map((part) => part.alias)).toEqual(["top", "leg"]);
  });
});
