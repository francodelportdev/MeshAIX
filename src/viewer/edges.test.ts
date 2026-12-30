import { BoxGeometry, CylinderGeometry, type BufferGeometry } from "three";
import { describe, expect, it } from "vitest";
import { findEdges } from "./edges";

/** Counts the edges that are always drawn, and the ones that depend on the camera. */
function countEdges(geometry: BufferGeometry): { sharp: number; smooth: number } {
  const positions = geometry.getAttribute("position").array as Float32Array;
  // A geometry of Three.js does not repeat its points exactly, unlike the ones of the engine.
  const rounded = positions.map((value) => Math.round(value * 1e4) / 1e4 + 0);
  const { sides } = findEdges(rounded, new Uint32Array(geometry.index?.array ?? []));
  const counts = { sharp: 0, smooth: 0 };
  for (let edge = 0; edge < sides.length; edge += 6) {
    const isOpposite = [0, 1, 2].every((axis) => sides[edge + axis] === -sides[edge + axis + 3]);
    counts[isOpposite ? "sharp" : "smooth"] += 1;
  }
  return counts;
}

describe("edges", () => {
  it("finds the edges of a box without the diagonals of its faces", () => {
    expect(countEdges(new BoxGeometry(1, 2, 3))).toEqual({ sharp: 12, smooth: 0 });
  });

  it("keeps the walls of a round cylinder only as an outline", () => {
    expect(countEdges(new CylinderGeometry(1, 1, 2, 32))).toEqual({ sharp: 64, smooth: 32 });
  });

  it("shows every wall of a low poly cylinder", () => {
    expect(countEdges(new CylinderGeometry(1, 1, 2, 8))).toEqual({ sharp: 24, smooth: 0 });
  });
});
